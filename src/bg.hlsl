// The big picture behind everything: fades from one picture to the next, drifts slowly, and gets darker where text goes.
Texture2D A : register(t0); Texture2D B : register(t1); Texture2D As : register(t2); Texture2D Bs : register(t3); // As and Bs: the same, small and blurred
SamplerState S : register(s0);
cbuffer C : register(b0) {
  float4 a0; // picture A: moved x, moved y, size, strength
  float4 a1; // its shape (width / height), kind (0 fills, 1 tall at the right, 2 wide at the top), pixels of the small copy
  float4 b0; float4 b1;
  float4 m;  // from A to B (0..1), blur, darker, shade for text
  float4 r;  // width, height, seconds, how far it's a note's banner
  float4 n;  // the dark colour, which takes on some of the picture's, and how far the banner has scrolled (in heights)
  float4 s0; // rain, drops on the glass, snow, sparks
  float4 s1; // stars, fireflies, dust, waves of light
  float4 s2; // mist, wind, lightning and where it struck
  float4 s3; // the light of the hour: its colour, and how much
  float4 s4; // the accent colour, and how strong all of this is
  float4 s5; // how strong the colours are, how light the picture is, colder or warmer
};
struct V { float4 p : SV_Position; float2 uv : TEXCOORD0; };
V vs(uint i : SV_VertexID) { V o; o.uv = float2((i << 1) & 2, i & 2); o.p = float4(o.uv * float2(2, -2) + float2(-1, 1), 0, 1); return o; }

// Reads a small picture smoothly (cubic), so its pixels don't show.
float3 soft(Texture2D t, float2 uv, float2 size) {
  float2 p = uv * size - 0.5, f = frac(p); p -= f;
  float2 w0 = (1 - f) * (1 - f) * (1 - f) / 6, w1 = (4 - 6 * f * f + 3 * f * f * f) / 6, w3 = f * f * f / 6, w2 = 1 - w0 - w1 - w3;
  float2 g0 = w0 + w1, g1 = w2 + w3, h0 = (p - 0.5 + w1 / g0) / size, h1 = (p + 1.5 + w3 / g1) / size;
  return (t.SampleLevel(S, float2(h0.x, h0.y), 0).rgb * g0.x + t.SampleLevel(S, float2(h1.x, h0.y), 0).rgb * g1.x) * g0.y + (t.SampleLevel(S, float2(h0.x, h1.y), 0).rgb * g0.x + t.SampleLevel(S, float2(h1.x, h1.y), 0).rgb * g1.x) * g1.y;
}
float2 fill(float2 uv, float shape, float screen) { return shape > screen ? float2(0.5 + (uv.x - 0.5) * screen / shape, uv.y) : float2(uv.x, 0.5 + (uv.y - 0.5) * shape / screen); }

// back: the same place, very blurred
float3 look(Texture2D t, Texture2D s, float2 uv, float4 p, float4 q, float blur, out float3 back) {
  float screen = r.x / r.y; float2 at = 0.5 + (uv - 0.5) / p.z - p.xy;
  float2 small = float2(q.z, max(1, round(q.z / q.x)));
  float3 c; back = soft(s, fill(at, q.x, screen), small);
  if (q.y < 0.5) c = t.Sample(S, fill(at, q.x, screen)).rgb;
  else if (q.y < 1.5) { // tall: at the right, fading out to the left
    float wide = q.x / screen, x = (at.x - (1 - wide)) / wide; float k = smoothstep(0, 0.42, x);
    c = lerp(back * 0.5, t.Sample(S, float2(saturate(x), at.y)).rgb, k * step(x, 1.002));
  } else { // wide: across the top, melting into its own colours below
    float tall = max(screen / q.x, 0.66); float2 u = float2(0.5 + (at.x - 0.5) * screen / (q.x * tall), at.y / tall);
    c = lerp(back * 0.8, t.Sample(S, u).rgb, 1 - smoothstep(0.52, 1.0, u.y));
  }
  return lerp(c, back * 0.62, blur) * p.w;
}
static const float3 EYE = float3(0.3, 0.59, 0.11);
float ramp(float x, float x0, float x1, float x2, float y0, float y1) { return x < x1 ? lerp(y0, y1, smoothstep(x0, x1, x)) : lerp(y1, 0, smoothstep(x1, x2, x)); }
float hash(float2 p) { float3 q = frac(float3(p.xyx) * 0.1031); q += dot(q, q.yzx + 33.33); return frac((q.x + q.y) * q.z); }

/* ---------- What moves ---------- */
// Places are counted in heights of the screen: p.y goes from 0 to 1, p.x to its width.

float3 rain(float2 p, float t, float much, float wind) {
  float sum = 0;
  [unroll] for (int i = 0; i < 4; i++) {
    float near = i / 3.0, wide = lerp(0.009, 0.030, near), every = lerp(0.42, 1.25, near), len = lerp(0.09, 0.30, near);
    float2 q = p; q.x += p.y * wind * lerp(0.22, 0.34, near) + i * 3.7;
    float col = floor(q.x / wide), h = hash(float2(col, i * 7.3 + 1.0));
    float y = q.y / every - t * lerp(1.0, 2.1, near) * (0.85 + 0.3 * h) / every + h * 17.0;
    float drop = floor(y), f = frac(y);
    float on = step(hash(float2(col * 1.7 + i, drop)), much * lerp(0.62, 0.34, near));
    float tail = smoothstep(1 - len / every, 1, f);
    float x = abs(frac(q.x / wide) - 0.5 - (h - 0.5) * 0.6) * wide;
    sum += smoothstep(lerp(0.0009, 0.0021, near), 0, x) * tail * tail * on * lerp(0.28, 0.62, near);
  }
  return sum;
}
// Drops on a window: where they bend the light to, and how much of the glass they cover.
float3 drops(float2 p, float t, float much, out float shine) {
  float2 bend = 0; float cover = 0; shine = 0;
  [unroll] for (int i = 0; i < 3; i++) { // they appear, stay for a while and dry
    float size = i == 0 ? 0.062 : i == 1 ? 0.034 : 0.017; float2 g = p / size + i * 5.3, c = floor(g);
    float a = hash(c + i * 31.7), b = hash(c.yx + 7.7 + i * 13.1), life = frac(a * 7.1 + t * 0.045 * (0.4 + b));
    float rad = (0.12 + 0.20 * frac(a * 13.7)) * step(b, much * (i == 0 ? 0.42 : 0.75)) * smoothstep(0, 0.05, life) * (1 - smoothstep(0.55, 1, life));
    float2 d = frac(g) - 0.5 - (float2(a, b) - 0.5) * 0.44; d.y *= 0.88; float k = length(d) / max(rad, 1e-4);
    if (k < 1) { float w = 1 - smoothstep(0.82, 1, k); bend = lerp(bend, -d / rad, w); cover = max(cover, w); shine += w * (smoothstep(0.55, 0.1, length(d / rad - float2(-0.36, -0.46))) * 0.8 - 0.18 * smoothstep(0.2, 1, k)); }
  }
  [unroll] for (int j = 0; j < 2; j++) { // and some run down, and leave a trail
    float wide = j == 0 ? 0.105 : 0.068, col = floor(p.x / wide + j * 0.37), h = hash(float2(col, 3.1 + j * 9.7));
    if (h > much * 0.8) continue;
    float s = t * lerp(0.045, 0.11, frac(h * 17.0)) + h * 23.0, f = frac(s); f = f + 0.075 * sin(f * 31.0 + h * 40.0) * f * (1 - f) * 4; // it sticks, then slips
    float y = f * 1.5 - 0.2, rad = lerp(0.0075, 0.0125, frac(h * 5.0));
    float cx = (col - j * 0.37 + 0.5 + 0.26 * sin(y * 9.0 + h * 50.0) * sin(y * 23.0 + h * 9.0)) * wide;
    float2 d = (p - float2(cx, y)) / rad; d.y *= d.y < 0 ? 0.62 : 1.0; float k = length(d);
    if (k < 1) { float w = 1 - smoothstep(0.8, 1, k); bend = lerp(bend, -d, w); cover = max(cover, w); shine += w * (smoothstep(0.55, 0.1, length(d - float2(-0.36, -0.46))) * 0.9 - 0.18 * smoothstep(0.2, 1, k)); }
    float up = y - p.y; if (up > 0 && up < 0.42) { // what it left behind
      float tx = (col - j * 0.37 + 0.5 + 0.26 * sin(p.y * 9.0 + h * 50.0) * sin(p.y * 23.0 + h * 9.0)) * wide; float cell = 0.017, n = floor(p.y / cell), a = hash(float2(n, col + 0.5));
      float2 e = float2(p.x - tx - (a - 0.5) * 0.004, (frac(p.y / cell) - 0.5) * cell) / (rad * 0.46 * (1 - up / 0.42) * (0.5 + 0.5 * a)); float m = length(e);
      if (m < 1) { float w = 1 - smoothstep(0.7, 1, m); bend = lerp(bend, -e, w); cover = max(cover, w); }
      cover = max(cover, 0.7 * smoothstep(rad * 0.8, rad * 0.35, abs(p.x - tx)) * (1 - up / 0.42)); // a clear path in the mist
    }
  }
  return float3(bend, cover);
}
float snow(float2 p, float t, float much, float wind) {
  float sum = 0;
  [unroll] for (int i = 0; i < 5; i++) {
    float near = i / 4.0, size = lerp(0.045, 0.17, near); float2 q = p; q.y -= t * lerp(0.028, 0.105, near); q.x -= t * wind * lerp(0.02, 0.07, near) - 0.016 * sin(t * 0.5 + i * 2.1 + q.y * 7.0);
    float2 g = q / size + i * 9.1, c = floor(g); float a = hash(c + i * 3.3), b = hash(c.yx + 5.1); float2 d = frac(g) - 0.5 - (float2(a, b) - 0.5) * 0.7;
    float rad = lerp(0.030, 0.062, frac(a * 9.7)); sum += smoothstep(rad, rad * lerp(0.35, 0.0, near), length(d)) * step(frac(b * 7.7), much * 0.75) * lerp(0.4, 0.75, near);
  }
  return sum;
}
float3 sparks(float2 p, float2 uv, float t, float much, float wind) {
  float3 c = 0;
  [unroll] for (int i = 0; i < 4; i++) {
    float near = i / 3.0, size = lerp(0.050, 0.14, near); float2 q = p; q.y += t * lerp(0.05, 0.14, near); q.x += 0.02 * sin(t * 0.9 + q.y * 9.0 + i * 1.9) - t * wind * 0.03;
    float2 g = q / size + i * 7.7, k = floor(g); float a = hash(k + i * 3.3), b = hash(k.yx + 5.1); float2 d = frac(g) - 0.5 - (float2(a, b) - 0.5) * 0.7;
    float rad = lerp(0.016, 0.036, frac(a * 9.7)), l = length(d), live = 0.6 + 0.4 * sin(t * (5 + 7 * a) + b * 40);
    float up = saturate(1.15 - (1 - uv.y) * lerp(1.0, 1.7, frac(b * 3.3))); // most of them don't get far
    c += lerp(float3(1, 0.36, 0.08), float3(1, 0.72, 0.30), a) * (1.3 * smoothstep(rad, rad * 0.2, l) + 0.30 * pow(saturate(1 - l / (rad * 9)), 2)) * step(frac(b * 7.7), much * 0.62) * live * up;
  }
  float glow = 0.82 + 0.10 * sin(t * 7.3) * sin(t * 4.1 + 1.0) + 0.08 * sin(t * 13.7);
  return c + float3(1, 0.40, 0.12) * 0.30 * much * glow * pow(uv.y, 2.6);
}
float stars(float2 p, float2 uv, float t, float much) {
  float sum = 0;
  [unroll] for (int i = 0; i < 2; i++) {
    float size = i == 0 ? 0.022 : 0.041; float2 g = p / size + i * 13.7, c = floor(g); float a = hash(c + i * 3.3), b = hash(c.yx + 5.1); float2 d = (frac(g) - 0.5 - (float2(a, b) - 0.5) * 0.8) * size;
    float bright = pow(frac(a * 31.7), 3), l = length(d); sum += step(frac(b * 7.7), much * 0.46) * (0.42 + 1.1 * bright) * (smoothstep(0.0014 + 0.0013 * bright, 0, l) + 0.16 * bright * smoothstep(0.013, 0, l)) * (0.72 + 0.28 * sin(t * (0.7 + 2.3 * a) + b * 60));
  }
  // Now and then one falls.
  float every = 13.0, n = floor(t / every), f = (t - n * every) / 0.8; float h = hash(float2(n, 7.0)); if (f < 1 && h < 0.75) {
    float2 from = float2(lerp(0.25, 1.6, hash(float2(n, 1.0))), lerp(0.04, 0.3, h)), way = normalize(float2(-0.9, 0.42)); float2 q = p - from; float along = dot(q, way), side = abs(dot(q, float2(-way.y, way.x))); float head = f * 0.62;
    sum += smoothstep(0.0022, 0, side) * smoothstep(head - 0.2, head, along) * step(along, head) * step(0, along) * sin(f * 3.1416) * 1.1;
  }
  return sum * (1 - 0.92 * smoothstep(0.42, 1.0, uv.y));
}
float3 flies(float2 p, float t, float much, float wide) {
  float sum = 0;
  [unroll] for (int i = 0; i < 22; i++) {
    float a = hash(float2(i, 1.7)), b = hash(float2(i, 5.3)); if (b > much + 0.1) continue;
    float2 at = float2(lerp(0.04, 0.96, a) * wide + 0.07 * sin(t * 0.21 + a * 40) + 0.03 * sin(t * 0.63 + b * 17), 0.46 + 0.46 * frac(b * 7.3 + a) + 0.045 * cos(t * 0.27 + b * 30) + 0.02 * sin(t * 0.8 + a * 9));
    float blink = pow(saturate(sin(t * (0.5 + 0.5 * a) + b * 50) * 0.5 + 0.5), 5), l = length(p - at); sum += blink * (1.25 * smoothstep(0.0040, 0.0010, l) + 0.40 * exp(-l * 62));
  }
  return float3(0.80, 1.0, 0.36) * sum;
}
float dust(float2 p, float t, float much) {
  float sum = 0;
  [unroll] for (int i = 0; i < 4; i++) {
    float near = i / 3.0, size = lerp(0.075, 0.34, near); float2 q = p + float2(t * lerp(0.0035, 0.013, near), 0.016 * sin(t * 0.17 + i) - t * 0.0045); q.x += 0.012 * sin(q.y * 11 + t * 0.23 + i * 2.0);
    float2 g = q / size + i * 11.3, c = floor(g); float a = hash(c + i * 3.3), b = hash(c.yx + 5.1); float2 d = frac(g) - 0.5 - (float2(a, b) - 0.5) * 0.7; float rad = lerp(0.018, 0.052, frac(a * 9.7)), live = 0.5 + 0.5 * sin(t * (0.25 + 0.4 * a) + b * 40);
    sum += smoothstep(rad, rad * lerp(0.2, 0.55, near), length(d)) * step(frac(b * 7.7), much * 0.7) * live * lerp(0.80, 0.26, near);
  }
  return sum;
}
// Silk that glows: threads that swing together, a little apart.
float waves(float2 p, float t) {
  float sum = 0;
  [unroll] for (int i = 0; i < 3; i++) {
    float a = i * 2.1, base = 0.60 + 0.075 * i + 0.075 * sin(p.x * (1.25 + 0.2 * i) + t * (0.10 + 0.03 * i) + a) + 0.035 * sin(p.x * 2.9 - t * 0.13 + a * 1.7), wide = 0.008 + 0.017 * (0.5 + 0.5 * sin(p.x * 1.1 + t * 0.09 + a));
    [unroll] for (int k = 0; k < 6; k++) { float d = abs(p.y - base - (k - 2.5) * wide * (0.6 + 0.4 * sin(p.x * 2.1 + t * 0.17 + k * 0.5 + a))); sum += exp(-d * 420) * 0.17 + exp(-d * 60) * 0.018; }
    float under = p.y - base; sum += under > 0 ? exp(-under * 7) * 0.045 : exp(under * 22) * 0.035;
  }
  return sum;
}
float blot(float2 p) { float2 c = floor(p), f = frac(p); f = f * f * (3 - 2 * f); return lerp(lerp(hash(c), hash(c + float2(1, 0)), f.x), lerp(hash(c + float2(0, 1)), hash(c + 1), f.x), f.y); }
float mist(float2 p, float t, float wind) { float2 q = p * float2(1.5, 3.4) - float2(t * (0.035 + 0.16 * wind), 0); return blot(q) * 0.52 + blot(q * 2.1 + 4.7 - float2(t * 0.03, 0)) * 0.30 + blot(q * 4.3 + 9.1) * 0.18; }

float shade(float2 uv, float light) { // dark pictures need less of it for the text to stand out
  float need = lerp(0.74, 1.14, smoothstep(0.08, 0.5, light)), up = 1 - uv.y;
  float a = 1 - saturate(need * ramp(uv.y, 0, 0.25, 0.52, 0.62, 0.4)), b = 1 - saturate(need * ramp(uv.x, 0, 0.42, 0.75, 0.72, 0.3)), d = 1 - saturate(need * ramp(up, 0, 0.32, 0.64, 0.93, 0.62));
  return 1 - a * b * d;
}
// How the picture looks: what the Look studio and the light of the hour make of it.
float3 grade(float3 c) { c = max(0, lerp(dot(c, EYE).xxx, c, s5.x)) * s5.y; c *= float3(1 + 0.26 * s5.z, 1 + 0.03 * s5.z, 1 - 0.28 * s5.z); return lerp(c, c * s3.rgb, s3.a); }
// live: with everything that moves. Without it, it's a much smaller program, so the first picture is there sooner.
float3 paint(V i, uniform bool live) {
  float2 uv = i.uv; float3 c, back, other;
  float2 bu = float2(uv.x, uv.y + n.w * r.w);
  float blur = m.y, t = r.z, wet = 0, shine = 0; float2 p = float2(uv.x * r.x / r.y, uv.y);
  if (live) { [branch] if (s0.y * s4.w > 0) { float3 d = drops(p, t, s0.y, shine); wet = s0.y * s4.w; bu += d.xy * d.z * float2(r.y / r.x, 1) * 0.055 * wet; blur = lerp(blur, max(blur, 0.40 * (1 - d.z)), min(1, wet * 1.6)); shine *= wet; } }
  if (m.x <= 0) c = look(A, As, bu, a0, a1, blur, back); else if (m.x >= 1) c = look(B, Bs, bu, b0, b1, blur, back); else { c = look(A, As, bu, a0, a1, blur, back); c = lerp(c, look(B, Bs, bu, b0, b1, blur, other), m.x); back = lerp(back, other, m.x); }
  c = lerp(dot(c, EYE).xxx, c, 1.1); c += saturate(1 - c) * back * back * 0.3 * (1 - blur); // livelier, with light around the bright parts
  c = grade(c); back = grade(back);
  float dark = shade(uv, dot(back, EYE)) * m.w * (1 - r.w);
  if (live) { [branch] if (s4.w > 0) {
    float k = s4.w * (1 - 0.5 * dark);
    if (s2.x > 0) { float f = mist(p, t, s2.y) * smoothstep(0.05, 0.95, uv.y); c = lerp(c, back * 0.75 + 0.10, saturate(f * 1.25 - 0.25) * s2.x * k); }
    if (s1.x > 0) c += float3(0.92, 0.96, 1.1) * stars(p, uv, t, s1.x) * k * saturate(1.3 - 1.9 * dot(c, EYE));
    if (s1.w > 0) c += lerp(back * 1.6 + 0.12, s4.rgb, 0.62) * waves(p, t) * s1.w * k * 1.9;
    if (s1.z > 0) c += (back * 1.5 + 0.22) * dust(p, t, s1.z) * k;
    if (s1.y > 0) c += flies(p, t, s1.y, r.x / r.y) * k;
    if (s0.z > 0) c += (0.55 + back * 0.6) * snow(p, t, s0.z, s2.y) * k;
    if (s0.x > 0) c += (0.30 + back * 0.9) * rain(p, t, s0.x, s2.y) * k * 0.95;
    if (s0.w > 0) c += sparks(p, uv, t, s0.w, s2.y) * k;
    c += shine * (0.16 + back * 0.5) * (1 - 0.5 * dark);
    c += (0.16 + back * 1.3) * float3(0.86, 0.92, 1.1) * s2.z * s4.w * (0.35 + 0.65 * exp(-abs(uv.x - s2.w) * 2.4)) * (1 - 0.55 * uv.y);
  } }
  c = lerp(c, n.rgb, dark);
  // A note: its picture is a banner that melts into the night, and moves up as you read.
  float g = smoothstep(0.1, 0.55, bu.y) * 0.97 + smoothstep(0.5, 0.62, bu.y) * 0.03;
  c = lerp(c, n.rgb, r.w * saturate(g + 0.12));
  c = lerp(c, n.rgb, m.z);
  c += (hash(i.p.xy) + hash(i.p.yx + 57.3) - 1) / 255; // a trace of noise, so dark colours don't show steps
  return c;
}
float4 ps(V i) : SV_Target { return float4(paint(i, true), 1); }
float4 ps_calm(V i) : SV_Target { return float4(paint(i, false), 1); }
// A picture as it is, to make a plain one from a squeezed one.
float4 ps_copy(V i) : SV_Target { return float4(A.SampleLevel(S, i.uv, 0).rgb, 1); }
// What you see through frosted glass: the same, very blurred and a little lighter.
float4 ps_glass(V i) : SV_Target {
  float2 uv = i.uv, bu = float2(uv.x, uv.y + n.w * r.w); float3 a, b; look(A, As, bu, a0, a1, 1, a); look(B, Bs, bu, b0, b1, 1, b); float3 c = lerp(a, b, saturate(m.x));
  c = grade(c); float l = dot(c, EYE); c = saturate(lerp(l.xxx, c, 1.35)); c *= 0.5 / max(0.5, l);
  float g = smoothstep(0.1, 0.55, bu.y); c = lerp(c, n.rgb, max(m.w * (1 - r.w) * shade(uv, l) * 0.82, r.w * g * 0.9)); c = lerp(c, n.rgb, m.z * 0.85); return float4(c, 1);
}
// The same with the interface on top, when that didn't change.
Texture2D Sheet : register(t4);
float4 sheet(V i, uniform bool live) { float4 s = Sheet.Load(int3(i.p.xy, 0)); return s.a > 0.998 ? float4(s.rgb, 1) : float4(paint(i, live) * (1 - s.a) + s.rgb, 1); }
float4 ps_sheet(V i) : SV_Target { return sheet(i, true); }
float4 ps_sheet_calm(V i) : SV_Target { return sheet(i, false); }
