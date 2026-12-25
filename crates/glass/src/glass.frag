#version 330 core
// Lichtfeld, Glasscheiben und Soundbar in einem Durchgang. Koordinaten in Punkten, Ursprung oben links.
layout(location = 0, index = 0) out vec4 color;
layout(location = 0, index = 1) out vec4 share; // Anteil dieses Durchgangs, der Rest bleibt, wie er war
uniform vec2  u_size;        // Fenstergröße
uniform float u_ppp;         // Pixel je Punkt
uniform float u_time;        // Sekunden
uniform vec2  u_mouse;       // Mauslicht, folgt mit 80 ms
uniform vec2  u_mouse_field; // Lichtfeld, folgt mit 600 ms
uniform float u_mouse_on;    // 0..1, weich ein- und ausgeblendet
uniform float u_level;       // 0..1, geglättete Lautheit
uniform vec3  u_old[4];      // alte Palette in OKLab: Grundton, Licht 1, 2, 3
uniform vec3  u_new[4];      // neue Palette in OKLab
uniform float u_change;      // 0..1, Farbwechsel vom Cover aus
uniform vec2  u_origin;      // Mitte des Covers im Player
uniform vec3  u_accent;      // Akzent, linear
uniform vec4  u_panes[3];    // x, y, Breite, Höhe
uniform vec4  u_player;      // Player-Scheibe
uniform float u_pos;         // 0..1, Position im Titel
uniform float u_hist[96];    // Ausschlag, neuester Wert zuerst, 60 Werte pro Sekunde
uniform float u_glass[3];    // Durchlass je Scheibe: 0.35, große Lyrics-Scheibe 0.50
uniform vec2  u_fade;        // von (durchsichtig) bis (deckend) in y; gleich = überall deckend
uniform vec4  u_look;        // Durchsicht im Lichtfeld und in den Scheiben, Kantenlicht, Farbkraft
uniform sampler2D u_shade;   // 1, wo Text und Symbole stehen
uniform float u_veil;        // 1, wenn u_shade gilt
uniform float u_thick;       // 0..1, Soundbar bei Hover dicker (3 auf 5 Punkte)
uniform float u_calm;        // 0..1, Ruheansicht: Scheiben und Soundbar weg, Cover in der Mitte
uniform vec4  u_cover;       // Lage des fliegenden Covers
uniform vec3  u_glow[2];     // Licht links und rechts davon, linear
uniform float u_shine;       // seine Helligkeit
uniform float u_dim;         // Anteil rechts, schwächer neben Lyrics
const vec3 INK = vec3(0.896, 0.905, 0.888);   // #F3F4F2 linear

vec3 oklab_to_linear(vec3 c) {
    vec3 t = vec3(c.x + 0.3963377774*c.y + 0.2158037573*c.z,
                  c.x - 0.1055613458*c.y - 0.0638541728*c.z,
                  c.x - 0.0894841775*c.y - 1.2914855480*c.z);
    t = t*t*t;
    return max(vec3( 4.0767416621*t.x - 3.3077115913*t.y + 0.2309699292*t.z,
                    -1.2684380046*t.x + 2.6097574011*t.y - 0.3413193965*t.z,
                    -0.0041960863*t.x - 0.7034186147*t.y + 1.7076147010*t.z), 0.0);
}
vec3 field(vec2 p, vec3 c[4]) {               // drei weiche Farbflecken über dem Grundton
    float a = u_size.x / u_size.y;
    vec2 u = vec2(p.x / u_size.x * a, p.y / u_size.y);
    vec2 k = (u_mouse_field / u_size - 0.5) * vec2(a, 1.0) * 0.03 * u_mouse_on;
    vec2 da = u - vec2(0.16*a, 0.16) - 0.06*vec2(sin(u_time*0.11), cos(u_time*0.09)) - k;
    vec2 db = u - vec2(0.86*a, 0.26) - 0.07*vec2(cos(u_time*0.08), sin(u_time*0.13)) + 0.6*k;
    vec2 dc = u - vec2(0.42*a, 1.02) - 0.06*vec2(sin(u_time*0.10 + 2.0), cos(u_time*0.07)) - 0.4*k;
    vec4 w = vec4(0.22, exp(-dot(da,da)/0.30), exp(-dot(db,db)/0.24), exp(-dot(dc,dc)/0.26));
    vec3 lab = (c[0]*w.x + c[1]*w.y + c[2]*w.z + c[3]*w.w) / (w.x + w.y + w.z + w.w);
    lab.yz *= u_look.w;
    return oklab_to_linear(lab) * (1.0 + 0.14*u_level);
}
vec3 light(vec2 p) {                          // neue Farbe breitet sich vom Player-Cover aus
    if (u_change <= 0.0) return field(p, u_old);
    float r = u_change * 1.5, d = distance(p, u_origin) / u_size.x;
    return mix(field(p, u_old), field(p, u_new), 1.0 - smoothstep(r - 0.35, r, d));
}
float box(vec2 p, vec4 r, float k) {
    vec2 q = abs(p - r.xy - r.zw*0.5) - r.zw*0.5 + k;
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - k;
}
float hist(float i) {                         // Catmull-Rom durch den Verlaufspuffer
    i = clamp(i, 0.0, 94.99); int k = int(i); float f = i - float(k);
    float a = u_hist[max(k-1, 0)], b = u_hist[k], c = u_hist[k+1], d = u_hist[min(k+2, 95)];
    return b + 0.5*f*(c - a + f*(2.0*a - 5.0*b + 4.0*c - d + f*(3.0*(b - c) + d - a)));
}
float wave(float x) {                         // Welle läuft vom Abspielkopf nach außen
    float d = abs(x - u_player.x - u_pos*u_player.z);
    return 11.0 * hist(d / 8.0) * exp(-d / 280.0);
}
vec3 glass(vec2 p, float d, vec4 r, vec3 f, float k) {
    float s = -d, e = pow(clamp(1.0 - s/10.0, 0.0, 1.0), 2.0);
    vec2  c = (p - r.xy - r.zw*0.5) / (r.zw*0.5);
    float line = 1.0 - smoothstep(0.35, 1.25, s);
    float top  = smoothstep(0.0, 1.0, -c.y) * smoothstep(1.4, 0.9, abs(c.x));
    float m    = distance(p, u_mouse);
    float rim  = exp(-m*m / (2.0*90.0*90.0)) * u_mouse_on;
    return f*mix(k, k + 0.27, e) + u_look.z*(line*(0.022 + 0.10*top) + rim*(0.50*line + 0.05*e));
}
vec2 clear(vec2 p, float d, vec4 r) {         // Durchlass zum Desktop und Deckkraft der hellen Linie; an der Kante ist Glas dichter
    float s = max(-d, 0.0), e = pow(clamp(1.0 - s/10.0, 0.0, 1.0), 2.0);
    float top = smoothstep(0.0, 1.0, (r.y + r.w*0.5 - p.y) / (r.w*0.5));
    return vec2(u_look.y*(1.0 - 0.45*e), (1.0 - smoothstep(0.35, 1.25, s)) * (0.25 + 0.45*top));
}
float beam(vec2 c) {                          // c: Abstand von der Covermitte in Coverbreiten, nach außen positiv
    float x = max(c.x - 0.40, 0.0);
    float side = smoothstep(-0.35, 0.40, c.x);           // über und unter dem Cover läuft es zur Mitte aus
    return side * (0.62*exp(-x*x/0.052 - c.y*c.y/0.15) + 0.38*exp(-x*x/0.26 - c.y*c.y/0.34));
}
void main() {
    vec2 p = vec2(gl_FragCoord.x, u_size.y*u_ppp - gl_FragCoord.y) / u_ppp;
    float veil = u_veil * texture(u_shade, gl_FragCoord.xy / (u_size*u_ppp)).r;
    vec3 f = light(p) * mix(u_look.w*u_look.w*u_look.w, VEIL_DIM, veil), v = f*mix(0.92, 0.50, u_calm);
    vec2 thru = vec2(u_look.x*mix(1.0, 0.68, u_calm), 0.0);  // Durchlass, fest gezeichnete Teile; in Ruhe zählt das Coverlicht mehr
    float on = 1.0 - u_calm;
    for (int i = 0; i < 3; i++) {
        float d = box(p, u_panes[i], 10.0);
        if (d < 1.0) {
            float a = on*(1.0 - smoothstep(-0.5, 0.5, d));
            v = mix(v, glass(p, min(d, 0.0), u_panes[i], f, u_glass[i]), a);
            thru = mix(thru, clear(p, d, u_panes[i]), a);
        }
    }
    // Player-Scheibe: ihre Oberkante IST die Soundbar und wölbt sich mit der Welle
    float w = wave(p.x);
    vec2  q = vec2(p.x, p.y + w*(1.0 - smoothstep(u_player.y, u_player.y + 40.0, p.y)));
    float d = box(q, u_player, 10.0);
    if (d < 1.0) {
        float a = on*(1.0 - smoothstep(-0.5, 0.5, d));
        v = mix(v, glass(q, min(d, 0.0), u_player, f, 0.35), a);
        thru = mix(thru, clear(q, d, u_player), a);
    }
    float x0 = u_player.x + u_pos*u_player.z, x1 = u_player.x + u_player.z;
    float e = abs(p.y + w - u_player.y - 1.0);
    float ends = on * smoothstep(u_player.x + 4.0, u_player.x + 14.0, p.x) * (1.0 - smoothstep(x1 - 14.0, x1 - 4.0, p.x));
    float played = 1.0 - smoothstep(x0 - 0.6, x0 + 0.6, p.x);
    float bar = (1.0 - smoothstep(1.0 + u_thick, 2.1 + u_thick, e)) * ends;
    v = mix(v, mix(INK*0.16, u_accent, played), bar);
    v += u_accent * smoothstep(0.0, 160.0, x0 - p.x) * ends * exp(-e/8.0) * (0.03 + 0.08*u_level);
    float head = box(p, vec4(x0 - 1.5, u_player.y - wave(x0) - 6.0, 3.0, 14.0), 1.5);
    float knob = on*(1.0 - smoothstep(-0.4, 0.6, head));
    v = mix(v, INK, knob);
    thru.y = max(thru.y, max(bar, knob));
    float dense = 0.0;                                   // Schatten und Licht decken den Desktop zu
    if (u_calm > 0.0) {
        float s = max(box(p - vec2(0.0, 0.035*u_cover.w), u_cover, 10.0), 0.0) / u_cover.w;
        float shadow = 0.55 * u_calm * exp(-s*s/0.0075);
        vec2 c = (p - u_cover.xy - 0.5*u_cover.zw) / u_cover.w;
        vec2 b = vec2(beam(vec2(-c.x, c.y)), beam(c)*u_dim) * u_shine * u_calm * u_calm;
        v = v*(1.0 - shadow) + u_glow[0]*b.x + u_glow[1]*b.y;
        dense = clamp(shadow + b.x + b.y, 0.0, 1.0);
    }
    v = pow(max(v, 0.0), vec3(1.0/2.2));                 // egui erwartet Gamma-kodierte Werte
    v += (fract(sin(dot(gl_FragCoord.xy, vec2(12.9898, 78.233))) * 43758.5453) - 0.5) * 0.012;
    float o = 1.0 - thru.x*(1.0 - dense)*(1.0 - thru.y);
    o = mix(o, max(o, VEIL_DENSE), veil);
    float t = u_fade.x == u_fade.y ? 1.0 : clamp((p.y - u_fade.x) / (u_fade.y - u_fade.x), 0.0, 1.0);
    color = vec4(v*o, o) * t;
    share = vec4(t);
}
