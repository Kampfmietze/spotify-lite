//! Lichtfeld, Glasscheiben und Soundbar in einem Durchgang (Shader aus Anhang A des Auftrags).
//!
//! Ablauf je Bild: `set_target` bei neuer Farbe, dann `paint` vor allen Bauteilen.
use egui::{Pos2, Rect};
use egui_glow::glow::{self, HasContext as _};
use lite_core::{
    Palette,
    style::{self, Look},
};
use std::sync::{Arc, Mutex};

const VERT: &str = "#version 330 core\nvoid main(){vec2 v=vec2((gl_VertexID<<1)&2,gl_VertexID&2);gl_Position=vec4(v*2.0-1.0,0.0,1.0);}";
const FRAG: &str = include_str!("glass.frag");
/// Weiche Flecken hinter Text und Symbolen, gezeichnet in eine kleine Maske.
const SHADE_VERT: &str = "#version 330 core
layout(location=0) in vec4 a_rect; layout(location=1) in float a_weight;
uniform vec2 u_size; uniform float u_soft; out vec2 p; flat out vec4 r; flat out float w;
void main(){vec2 c=vec2(gl_VertexID&1,gl_VertexID>>1);p=mix(a_rect.xy-u_soft,a_rect.zw+u_soft,c);r=a_rect;w=a_weight;
gl_Position=vec4(p.x/u_size.x*2.0-1.0,1.0-p.y/u_size.y*2.0,0.0,1.0);}";
const SHADE_FRAG: &str = "#version 330 core
in vec2 p; flat in vec4 r; flat in float w; uniform float u_soft; out vec4 o;
void main(){float d=length(max(max(r.xy-p,p-r.zw),0.0));float k=d/u_soft;o=vec4(w*exp(-4.0*k*k)*(1.0-smoothstep(0.7,1.0,k)));}";
/// Punkte je Bildpunkt der Maske
const SHADE_STEP: f32 = 4.0;

/// Fläche mit Text oder Symbolen und ihre Deckkraft
pub type Veil = (Rect, f32);

/// Wie eine neue Farbe ins Fenster kommt.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Change {
    /// Neuer Titel: breitet sich vom Cover im Player aus.
    FromCover,
    /// Von Hand geändert: das ganze Fenster blendet um.
    Direct,
    /// Neuer Titel in der Ruheansicht: überblendet überall gleich, so lange wie `FromCover`.
    Soft,
    Instant,
}

/// Ruheansicht: Licht und Schatten um das große Cover
#[derive(Clone, Copy)]
pub struct Calm {
    /// 0..1, wie weit die Ansicht da ist
    pub t: f32,
    pub cover: Rect,
    /// Licht links und rechts, linear
    pub glow: [[f32; 3]; 2],
    /// Helligkeit des Lichts, um 0..1
    pub shine: f32,
    /// Anteil davon auf der rechten Seite, unter 1, wenn dort Text steht
    pub dim: f32,
}

pub struct Scene {
    pub rect: Rect,
    /// Bis zu drei Scheiben mit ihrem Durchlass. Fehlende sind `Rect::NOTHING`.
    pub panes: [(Rect, f32); 3],
    pub player: Rect,
    /// Mitte des Covers im Player
    pub origin: Pos2,
    /// 0..1, ohne Titel `None`: dann gibt es keinen Abspielkopf
    pub position: Option<f32>,
    pub hist: [f32; style::HIST],
    pub loudness: f32,
    /// 0..1, Soundbar unter der Maus
    pub bar_hover: f32,
    /// Maus im Fenster und Fenster im Fokus
    pub mouse: Option<Pos2>,
    pub look: Look,
    pub calm: Option<Calm>,
    /// Läuft die Lichtfeld-Uhr? Aus bei Pause und ohne Animationseffekte.
    pub moving: bool,
}

struct Gpu {
    program: glow::Program,
    vao: glow::VertexArray,
    shade: Shade,
}
/// Die Maske hinter Text und Symbolen
struct Shade {
    program: glow::Program,
    vao: glow::VertexArray,
    buffer: glow::Buffer,
    target: glow::Framebuffer,
    texture: glow::Texture,
    size: Mutex<[i32; 2]>,
}

/// Alles, was der Shader braucht, fertig berechnet.
struct Uniforms {
    size: [f32; 2],
    time: f32,
    mouse_light: [f32; 2],
    mouse_field: [f32; 2],
    mouse_on: f32,
    level: f32,
    old: [f32; 12],
    new: [f32; 12],
    change: f32,
    origin: [f32; 2],
    accent: [f32; 3],
    panes: [f32; 12],
    glass: [f32; 3],
    player: [f32; 4],
    pos: f32,
    hist: [f32; style::HIST],
    look: [f32; 4],
    thick: f32,
    calm: f32,
    cover: [f32; 4],
    glow: [f32; 6],
    shine: f32,
    dim: f32,
}

pub struct Glass {
    gpu: Arc<Gpu>,
    from: Palette,
    to: Palette,
    change: Change,
    /// 0..1
    progress: f32,
    time: f32,
    mouse_light: Pos2,
    mouse_field: Pos2,
    mouse_on: f32,
    /// Der Durchgang dieses Bildes, damit `fade` genau dieselben Pixel noch einmal zeichnen kann.
    last: Option<Arc<Uniforms>>,
    look: Option<Look>,
    look_moving: bool,
    shaded: bool,
    /// Entsteht erst nach dem Lichtfeld, wird aber vor ihm gebraucht: Gezeichnet wird ohnehin später.
    veils: Arc<Mutex<Vec<Veil>>>,
}

impl Glass {
    pub fn new(gl: &glow::Context, palette: Palette) -> Result<Self, String> {
        Ok(Self {
            gpu: Arc::new(Gpu::new(gl)?),
            from: palette,
            to: palette,
            change: Change::Instant,
            progress: 1.0,
            time: 20.0,
            mouse_light: Pos2::ZERO,
            mouse_field: Pos2::ZERO,
            mouse_on: 0.0,
            last: None,
            look: None,
            look_moving: false,
            shaded: false,
            veils: Arc::default(),
        })
    }

    pub fn set_target(&mut self, p: Palette, change: Change) {
        if p == self.to && change != Change::Instant {
            return;
        }
        // Mitten in einem Wechsel geht es von der gerade sichtbaren Mischung aus weiter.
        self.from = if change == Change::Instant { p } else { self.current() };
        self.to = p;
        self.change = change;
        self.progress = if change == Change::Instant { 1.0 } else { 0.0 };
    }

    /// Die gerade sichtbare Palette, auch für Bauteile (Akzent, Menüs).
    pub fn current(&self) -> Palette {
        self.from.mix(&self.to, ease_out(self.progress))
    }

    /// Braucht der Farbwechsel oder das Mauslicht noch Bilder?
    pub fn animating(&self) -> bool {
        self.progress < 1.0 || (self.mouse_on > 0.01 && self.mouse_on < 0.99) || self.look_moving
    }
    /// Hier stehen Text und Symbole. Nach den Bauteilen aufrufen, gilt für dieses Bild.
    pub fn set_veils(&self, v: Vec<Veil>) {
        if let Ok(mut old) = self.veils.lock() {
            *old = v;
        }
    }

    /// Schreibt die Zeit fort und legt den Durchgang in den Painter.
    pub fn paint(&mut self, painter: &egui::Painter, s: &Scene, dt: f32) {
        let dt = dt.clamp(0.0, 0.1);
        let span = if self.change == Change::Direct { style::T_MANUAL_COLORS } else { style::T_SONG_COLORS };
        self.progress = (self.progress + dt / span).min(1.0);
        if s.moving {
            self.time += dt;
        }
        let follow = |tau: f32| 1.0 - (-dt * 3.0 / tau).exp();
        if let Some(m) = s.mouse {
            if self.mouse_on < 0.01 {
                self.mouse_light = m;
                self.mouse_field = m;
            }
            self.mouse_light += (m - self.mouse_light) * follow(style::T_MOUSE_LIGHT);
            self.mouse_field += (m - self.mouse_field) * follow(style::T_FIELD_MOUSE);
        }
        self.mouse_on += (f32::from(u8::from(s.mouse.is_some())) - self.mouse_on) * follow(0.2);

        // Die Stufe gleitet wie eine Farbe, die von Hand geändert wurde.
        let was = self.look.unwrap_or(s.look);
        let near =
            |a: f32, b: f32| if (a - b).abs() < 0.004 { b } else { a + (b - a) * follow(style::T_MANUAL_COLORS) };
        let look = Look {
            field: near(was.field, s.look.field),
            pane: near(was.pane, s.look.pane),
            edge: near(was.edge, s.look.edge),
            tint: near(was.tint, s.look.tint),
        };
        self.look = Some(look);
        self.look_moving = look != s.look;

        let flat = |p: &Palette| {
            let mut o = [0.0; 12];
            for (i, c) in std::iter::once(&p.base).chain(&p.lights).enumerate() {
                o[i * 3..i * 3 + 3].copy_from_slice(&[c.l, c.a, c.b]);
            }
            o
        };
        let now = self.current();
        // Vom Cover aus mischt der Shader räumlich, sonst ist die Mischung schon fertig.
        let spread = self.change == Change::FromCover && self.progress < 1.0;
        let (old, new, change) = if spread {
            (flat(&self.from), flat(&self.to), ease_out(self.progress).max(0.001))
        } else {
            (flat(&now), flat(&now), 0.0)
        };
        let o = s.rect.min.to_vec2();
        let xywh = |r: Rect| {
            if r.is_positive() {
                [r.min.x - o.x, r.min.y - o.y, r.width(), r.height()]
            } else {
                [-4000.0, -4000.0, 1.0, 1.0]
            }
        };
        let mut panes = [0.0; 12];
        for (i, (r, _)) in s.panes.iter().enumerate() {
            panes[i * 4..i * 4 + 4].copy_from_slice(&xywh(*r));
        }
        let u = Uniforms {
            size: s.rect.size().into(),
            time: self.time,
            mouse_light: (self.mouse_light - o).into(),
            mouse_field: (self.mouse_field - o).into(),
            mouse_on: self.mouse_on,
            level: s.loudness,
            old,
            new,
            change,
            origin: (s.origin - o).into(),
            accent: now.accent.to_linear().map(|v| v.clamp(0.0, 1.0)),
            panes,
            glass: s.panes.map(|p| p.1),
            player: xywh(s.player),
            pos: s.position.map_or(-1.0, |p| p.clamp(0.0, 1.0)),
            hist: s.hist,
            look: [look.field, look.pane, look.edge, look.tint],
            thick: s.bar_hover,
            calm: s.calm.map_or(0.0, |c| c.t),
            cover: s.calm.map_or([0.0; 4], |c| xywh(c.cover)),
            glow: s.calm.map_or([0.0; 6], |c| std::array::from_fn(|i| c.glow[i / 3][i % 3])),
            shine: s.calm.map_or(0.0, |c| c.shine),
            dim: s.calm.map_or(1.0, |c| c.dim),
        };
        self.last = Some(Arc::new(u));
        self.shaded = look.field > 0.0;
        painter.add(self.pass(s.rect, [0.0, 0.0]));
    }

    /// Lässt Inhalt zum Rand hin auslaufen: Das Glas dieses Bildes legt sich mit steigender Deckkraft darüber.
    /// `bottom`: deckend an der Unterkante, sonst an der Oberkante von `rect`.
    pub fn fade(&self, rect: Rect, bottom: bool) -> egui::Shape {
        self.pass(rect, if bottom { [rect.top(), rect.bottom()] } else { [rect.bottom(), rect.top()] })
    }

    fn pass(&self, rect: Rect, fade: [f32; 2]) -> egui::Shape {
        // Nur der ganze Durchgang zeichnet die Maske, die Ränder lesen dieselbe noch einmal.
        let (veils, first) = (self.shaded.then(|| self.veils.clone()), fade[0] == fade[1]);
        let (gpu, Some(u)) = (self.gpu.clone(), self.last.clone()) else { return egui::Shape::Noop };
        egui::Shape::Callback(egui::PaintCallback {
            rect,
            callback: Arc::new(egui_glow::CallbackFn::new(move |info, p| {
                let gl = p.gl();
                let shaded = veils.as_ref().and_then(|v| v.lock().ok()).is_some_and(|v| {
                    if first {
                        gpu.shade.draw(gl, &v, rect);
                    }
                    !v.is_empty()
                });
                gpu.draw(gl, &u, fade, shaded, info.pixels_per_point);
            })),
        })
    }
}

fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

/// # Safety
/// Der GL-Kontext muss aktiv sein.
unsafe fn link(gl: &glow::Context, vert: &str, frag: &str) -> Result<glow::Program, String> {
    // SAFETY: laut Vertrag dieser Funktion
    unsafe {
        let program = gl.create_program()?;
        for (kind, src) in [(glow::VERTEX_SHADER, vert), (glow::FRAGMENT_SHADER, frag)] {
            let sh = gl.create_shader(kind)?;
            gl.shader_source(sh, src);
            gl.compile_shader(sh);
            if !gl.get_shader_compile_status(sh) {
                return Err(gl.get_shader_info_log(sh));
            }
            gl.attach_shader(program, sh);
            gl.delete_shader(sh);
        }
        gl.link_program(program);
        if !gl.get_program_link_status(program) {
            return Err(gl.get_program_info_log(program));
        }
        Ok(program)
    }
}

impl Shade {
    /// # Safety
    /// Der GL-Kontext muss aktiv sein.
    unsafe fn new(gl: &glow::Context) -> Result<Self, String> {
        // SAFETY: laut Vertrag dieser Funktion
        unsafe {
            let s = Self {
                program: link(gl, SHADE_VERT, SHADE_FRAG)?,
                vao: gl.create_vertex_array()?,
                buffer: gl.create_buffer()?,
                target: gl.create_framebuffer()?,
                texture: gl.create_texture()?,
                size: Mutex::new([0; 2]),
            };
            gl.bind_vertex_array(Some(s.vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(s.buffer));
            for (i, n, at) in [(0, 4, 0), (1, 1, 16)] {
                gl.enable_vertex_attrib_array(i);
                gl.vertex_attrib_pointer_f32(i, n, glow::FLOAT, false, 20, at);
                gl.vertex_attrib_divisor(i, 1);
            }
            gl.bind_vertex_array(None);
            gl.bind_buffer(glow::ARRAY_BUFFER, None);
            Ok(s)
        }
    }
    fn draw(&self, gl: &glow::Context, veils: &[Veil], window: Rect) {
        if veils.is_empty() {
            return;
        }
        let data: Vec<u8> = veils
            .iter()
            .flat_map(|(r, w)| {
                let (a, b) = (r.min - window.min, r.max - window.min);
                [a.x, a.y, b.x, b.y, *w]
            })
            .flat_map(f32::to_ne_bytes)
            .collect();
        let size = [window.width(), window.height()].map(|v| ((v / SHADE_STEP).ceil() as i32).max(1));
        // SAFETY: egui_glow ruft uns mit aktivem Kontext auf. Ziel, Ausschnitt und Schere stehen danach wie zuvor.
        unsafe {
            let screen = gl.get_parameter_framebuffer(glow::DRAW_FRAMEBUFFER_BINDING);
            let mut view = [0; 4];
            gl.get_parameter_i32_slice(glow::VIEWPORT, &mut view);
            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(self.target));
            if let Ok(mut old) = self.size.lock()
                && *old != size
            {
                *old = size;
                gl.active_texture(glow::TEXTURE0);
                gl.bind_texture(glow::TEXTURE_2D, Some(self.texture));
                gl.tex_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    glow::R8 as i32,
                    size[0],
                    size[1],
                    0,
                    glow::RED,
                    glow::UNSIGNED_BYTE,
                    glow::PixelUnpackData::Slice(None),
                );
                for (k, v) in [
                    (glow::TEXTURE_MIN_FILTER, glow::LINEAR),
                    (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
                    (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
                    (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
                ] {
                    gl.tex_parameter_i32(glow::TEXTURE_2D, k, v as i32);
                }
                gl.framebuffer_texture_2d(
                    glow::DRAW_FRAMEBUFFER,
                    glow::COLOR_ATTACHMENT0,
                    glow::TEXTURE_2D,
                    Some(self.texture),
                    0,
                );
            }
            gl.disable(glow::SCISSOR_TEST);
            gl.viewport(0, 0, size[0], size[1]);
            gl.clear_color(0.0, 0.0, 0.0, 0.0);
            gl.clear(glow::COLOR_BUFFER_BIT);
            gl.use_program(Some(self.program));
            gl.bind_vertex_array(Some(self.vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.buffer));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &data, glow::STREAM_DRAW);
            gl.uniform_2_f32(gl.get_uniform_location(self.program, "u_size").as_ref(), window.width(), window.height());
            gl.uniform_1_f32(gl.get_uniform_location(self.program, "u_soft").as_ref(), style::VEIL_SOFT);
            // 1 - (1 - a)(1 - b): Nahe Texte verschmelzen ohne Kante zu einer Fläche, über 1 geht es nie.
            gl.enable(glow::BLEND);
            gl.blend_equation(glow::FUNC_ADD);
            gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_COLOR);
            gl.draw_arrays_instanced(glow::TRIANGLE_STRIP, 0, 4, veils.len() as i32);
            gl.bind_buffer(glow::ARRAY_BUFFER, None);
            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, screen);
            gl.viewport(view[0], view[1], view[2], view[3]);
            gl.enable(glow::SCISSOR_TEST);
        }
    }
}

impl Gpu {
    fn new(gl: &glow::Context) -> Result<Self, String> {
        // SAFETY: Der GL-Kontext ist beim Aufruf aktiv, alle Objekte stammen aus ihm.
        unsafe {
            let values = format!("const float VEIL_DIM = {:?}, VEIL_DENSE = {:?};", style::VEIL_DIM, style::VEIL_DENSE);
            let program = link(gl, VERT, &FRAG.replacen("uniform", &format!("{values}\nuniform"), 1))?;
            Ok(Self { program, vao: gl.create_vertex_array()?, shade: Shade::new(gl)? })
        }
    }

    fn draw(&self, gl: &glow::Context, u: &Uniforms, fade: [f32; 2], shaded: bool, ppp: f32) {
        // SAFETY: egui_glow ruft uns mit aktivem Kontext auf und stellt danach seinen Zustand wieder her.
        unsafe {
            gl.use_program(Some(self.program));
            gl.bind_vertex_array(Some(self.vao));
            if fade[0] == fade[1] {
                gl.disable(glow::BLEND);
            } else {
                gl.enable(glow::BLEND);
                gl.blend_equation(glow::FUNC_ADD);
                gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC1_COLOR);
            }
            let loc = |n: &str| gl.get_uniform_location(self.program, n);
            let f1 = |n: &str, v: f32| gl.uniform_1_f32(loc(n).as_ref(), v);
            let f2 = |n: &str, v: [f32; 2]| gl.uniform_2_f32(loc(n).as_ref(), v[0], v[1]);
            f2("u_size", u.size);
            f2("u_fade", fade);
            f1("u_ppp", ppp);
            f1("u_time", u.time);
            f2("u_mouse", u.mouse_light);
            f2("u_mouse_field", u.mouse_field);
            f1("u_mouse_on", u.mouse_on);
            f1("u_level", u.level);
            f1("u_change", u.change);
            f2("u_origin", u.origin);
            f1("u_pos", u.pos);
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.shade.texture));
            gl.uniform_1_i32(loc("u_shade").as_ref(), 0);
            f1("u_veil", f32::from(u8::from(shaded)));
            gl.uniform_4_f32_slice(loc("u_look").as_ref(), &u.look);
            f1("u_thick", u.thick);
            f1("u_calm", u.calm);
            f1("u_shine", u.shine);
            f1("u_dim", u.dim);
            gl.uniform_4_f32_slice(loc("u_cover").as_ref(), &u.cover);
            gl.uniform_3_f32_slice(loc("u_glow[0]").as_ref(), &u.glow);
            gl.uniform_3_f32_slice(loc("u_old[0]").as_ref(), &u.old);
            gl.uniform_3_f32_slice(loc("u_new[0]").as_ref(), &u.new);
            gl.uniform_3_f32_slice(loc("u_accent").as_ref(), &u.accent);
            gl.uniform_4_f32_slice(loc("u_panes[0]").as_ref(), &u.panes);
            gl.uniform_4_f32_slice(loc("u_player").as_ref(), &u.player);
            gl.uniform_1_f32_slice(loc("u_hist[0]").as_ref(), &u.hist);
            gl.uniform_1_f32_slice(loc("u_glass[0]").as_ref(), &u.glass);
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
            gl.enable(glow::BLEND);
        }
    }
}
