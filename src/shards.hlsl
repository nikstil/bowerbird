// The shapes of the note maps, thousands in one go. Each is four rows in a list that stays on the chip: its points, its colour, and what it
// is. Only the camera and how each note shows change from picture to picture.
//   row 0: a.xy b.xy   row 1: c.xy d.xy   row 2: colour   row 3: kind, material, which note (-1: none), a number of its own
// Kinds: 0 a box (a middle, b half its size, c.x how round, c.y turned by, d.x its frame) 1 four corners 2 a disc (b.x radius, b.y ring)
//        3 a light (b.x radius) 4 a part of a ring (b.x radius, b.y half its width, c.x from, c.y how far) 5 a curve (b bends it, d.x half width)
Buffer<float4> List : register(t0);
Buffer<float4> State : register(t1); // for each note: how much of it shows, how lit it is, how grown it is, how fresh it is
cbuffer C : register(b0) {
  float4 screen; // width, height, where they fade at the top and at the bottom
  float4 edge;   // how high those two fades are, the time, how much of everything shows
  float4 cam;    // the point in the middle, how large it is, one point of the screen
  float4 mid;    // where the middle is on the screen, where the light comes from
};
cbuffer D : register(b1) { uint from; }; // the first of this run
struct V {
  float4 p : SV_Position; float2 d : TEXCOORD0; nointerpolation float4 ab : TEXCOORD1; nointerpolation float4 cd : TEXCOORD2;
  nointerpolation float4 c : COLOR; nointerpolation float4 k : TEXCOORD3; nointerpolation float4 s : TEXCOORD4;
};
static const float TAU = 6.2831853;

float h1(float n) { return frac(sin(n * 12.9898 + 4.1414) * 43758.5453); }
float h2(float2 p) { float3 q = frac(float3(p.xyx) * .1031); q += dot(q, q.yzx + 33.33); return frac((q.x + q.y) * q.z); }
float soft(float2 p) {
  float2 i = floor(p), f = frac(p); f = f * f * (3 - 2 * f);
  return lerp(lerp(h2(i), h2(i + float2(1, 0)), f.x), lerp(h2(i + float2(0, 1)), h2(i + 1), f.x), f.y);
}
float fbm(float2 p) { return soft(p) * .5 + soft(p * 2.03 + 7) * .28 + soft(p * 4.1 + 13) * .15 + soft(p * 8.3) * .07; }
float2 turn(float2 p, float a) { float s, c; sincos(a, s, c); return float2(p.x * c - p.y * s, p.x * s + p.y * c); }

V make(uint v, uint n, bool bent) {
  V o; float4 r0 = List.Load(n * 4), r1 = List.Load(n * 4 + 1), r3 = List.Load(n * 4 + 3);
  o.ab = r0; o.cd = r1; o.c = List.Load(n * 4 + 2); o.k = r3;
  o.s = r3.z < -.5 ? float4(1, 0, 1, 0) : State.Load((uint)(r3.z + .5));
  float pad = 1.5 / cam.z, kind = r3.x, grown = lerp(.3, 1, o.s.z); float2 at, side = float2((v & 1) ? 1 : -1, (v & 2) ? 1 : -1);
  if (!bent) {
    if (kind < .5) { float2 e = r0.zw + pad; o.d = side * e; at = r0.xy + turn(o.d * grown, r1.y); }
    else if (kind < 1.5) {
      float2 lo = min(min(r0.xy, r0.zw), min(r1.xy, r1.zw)) - pad, hi = max(max(r0.xy, r0.zw), max(r1.xy, r1.zw)) + pad;
      at = o.d = lerp(lo, hi, side * .5 + .5); float2 m = (r0.xy + r0.zw + r1.xy + r1.zw) / 4; at = m + (at - m) * grown;
    } else { float e = r0.z + pad + (kind < 2.5 ? r0.w / 2 : 0); o.d = side * e; at = r0.xy + o.d * grown; }
  } else {
    float s = (v >> 1) / 20.0, e = (v & 1) ? 1 : -1;
    if (kind < 4.5) { // the light of a trail reaches a little further than the trail
      float w = max(r0.w, .5 / cam.z) * (r3.y > .5 ? 5 : 1) + pad, a = r1.x + r1.y * grown * lerp(-.02, 1.02, s), q = r0.z + e * w;
      sincos(a, at.y, at.x); at = r0.xy + at * q; o.d = float2(s * 1.04 - .02, e * w);
    } else {
      float w = max(r1.z, .5 / cam.z) + pad; float2 x = lerp(r0.xy, r0.zw, s), y = lerp(r0.zw, r1.xy, s), way = y - x;
      way /= max(length(way), 1e-5); at = lerp(x, y, s) + float2(-way.y, way.x) * e * w; o.d = float2(s, e * w);
    }
  }
  float2 p = mid.xy + (at - cam.xy) * cam.z;
  o.p = o.s.x < .004 ? float4(9, 9, 9, 1) : float4(p / screen.xy * float2(2, -2) + float2(-1, 1), 0, 1);
  return o;
}
V vs_flat(uint v : SV_VertexID, uint n : SV_InstanceID) { return make(v, n + from, false); }
V vs_bent(uint v : SV_VertexID, uint n : SV_InstanceID) { return make(v, n + from, true); }

// How much a pattern of this size can still be seen. Finer than that it would only flicker.
float seen(float size) { return saturate((size * cam.z - 1.6) / 2.2); }
float3 film(float t) { return .5 + .5 * cos(TAU * (t + float3(0, .33, .67))); }
float box(float2 p, float2 b, float r) { float2 q = abs(p) - b + r; return length(max(q, 0)) + min(max(q.x, q.y), 0) - r; }
float seg(float2 p, float2 a, float2 b) { float2 q = p - a, w = b - a; return length(q - w * saturate(dot(q, w) / dot(w, w))); }

// A chip on a wafer: blocks of memory and logic between lanes, and pads around it.
float3 die(float2 p, float2 size, float3 c, float seed, float2 on, float lit, float fresh) {
  float2 q = p + size, all = size * 2; float pads = min(min(q.x, q.y), min(all.x - q.x, all.y - q.y));
  float2 lo = 7, hi = all - 7; float s = seed, near = 99;
  [unroll] for (int i = 0; i < 5; i++) {
    float2 w = hi - lo; float cut = lerp(.28, .72, h1(s));
    if (w.x > w.y) { float x = lo.x + w.x * cut; near = min(near, abs(q.x - x)); if (q.x < x) { hi.x = x; s = s * 1.7 + 1.3; } else { lo.x = x; s = s * 1.3 + 2.9; } }
    else { float y = lo.y + w.y * cut; near = min(near, abs(q.y - y)); if (q.y < y) { hi.y = y; s = s * 1.9 + .7; } else { lo.y = y; s = s * 1.1 + 4.1; } }
  }
  float id = h1(s), kind = h1(s + 9), lum = .30 + .55 * id, fine = seen(2.2), mid_ = seen(5);
  float2 cell = q - lo;
  if (kind < .42) lum *= 1 + .5 * fine * (step(.5, frac(cell.x / 2.2)) - .5) + .25 * mid_ * (step(.12, frac(cell.y / 9)) - .88);
  else if (kind < .78) lum *= 1 + .8 * fine * (h2(floor(cell / 1.9) + s) - .5) * step(.2, frac(cell.y / 1.9));
  else lum *= 1 + .35 * mid_ * (step(.5, frac((cell.x + cell.y) / 6)) - .5);
  float lane = saturate(near * cam.z * .7 - .2); lum *= lerp(.35, 1, lerp(1, lane, seen(3)));
  float3 rain = film(dot(on, float2(.00042, .00031)) + dot(mid.zw, float2(.0006, .0009)) + id * .22 + kind * .10);
  float3 o = lerp(c, rain * (.35 + c), .32) * lum * (.55 + .75 * fresh) ;
  if (pads < 6.5) {
    float along = (pads == q.x || pads == all.x - q.x) ? q.y : q.x, pad = step(1.6, pads) * step(pads, 5) * step(.38, frac(along / 4.6));
    o = lerp(float3(.03, .035, .045) + c * .10, float3(.95, .74, .36) * (.45 + .4 * fresh), lerp(.33, pad, seen(3.5)));
  }
  return o * (1 + lit * .35) + lit * .03;
}
// How far a gem reaches in a direction, for a cut and a radius of 1.
float reach(float a, float cut) {
  if (cut < .5) return 1;
  if (cut < 1.5) { float2 w = abs(float2(cos(a), sin(a))); float2 b = float2(1, .74); return min(min(b.x / max(w.x, 1e-3), b.y / max(w.y, 1e-3)), 1.42 / (w.x + w.y)); }
  if (cut < 2.5) { float2 w = abs(float2(cos(a), sin(a))); return .88 / max(w.x, w.y); }
  if (cut < 3.5) { float t = TAU / 3, f = abs(frac((a + TAU / 4) / t) - .5) * t; return .80 / (cos(f) * .62 + .38) ; }
  if (cut < 4.5) { float2 w = abs(float2(cos(a), sin(a))); float h = .62, r = (1 + h * h) / (2 * h), k = r - h; float b = k * w.y; return -b + sqrt(max(b * b + r * r - k * k, 0)); }
  if (cut < 5.5) { float t = TAU / 6, f = abs(frac(a / t + .5) - .5) * t; return .90 / cos(f); }
  if (cut < 6.5) { float y = -sin(a), up = saturate(y); return lerp(.80, 1.12, up * up * up); }
  float2 w = float2(cos(a), sin(a) / .72); return 1 / length(w);
}
float4 gem(float2 p, float r, float cut, float3 c, float seed, float lit, float fresh) {
  p = turn(p, (h1(seed) - .5) * .5 * (cut > .5 && cut < 2.5 ? .3 : 1));
  float a = atan2(p.y, p.x), far = length(p) / r / reach(a, cut), k = saturate((1 - far) * r * .9 * cam.z + .5);
  if (k <= 0) return 0;
  float n = cut < .5 || cut > 5.8 ? 16 : cut < 1.5 || cut < 2.5 && cut > 1.5 ? 8 : cut < 3.5 ? 12 : cut < 4.5 ? 16 : 12;
  float ring = far < .50 ? 0 : far < .70 ? 1 : far < .88 ? 2 : 3, t = a / TAU * n + (ring == 2 ? .5 : 0) + (ring == 0 ? .25 : 0), sector = floor(t), f = abs(frac(t) - .5);
  // Inside the table you see the back of the stone, once more broken into pieces.
  float back = 0, star = 1; if (ring == 0) {
    float q = far / .5, t8 = a / TAU * 8, tip = abs(frac(t8) - .5) * 2, low = lerp(.30, .58, tip), high = lerp(.96, .66, tip);
    back = q < low ? 7 : q < high ? 11 : 13; sector = q < low ? floor(t8 + .5) : q < high ? floor(t8) : floor(t8 + .5); star = min(abs(q - low), abs(q - high)) * .5;
  }
  float view = dot(mid.zw + cam.xy * .5, float2(.006, .004)), one = h1(sector * 3.1 + ring * 17 + back + seed * 31);
  float b = .5 + .5 * cos(TAU * (one * 2.3 + view + a / TAU)); b = b * b * .9 + .12;
  float facing = .5 + .5 * dot(float2(cos((sector + .5) / n * TAU), sin((sector + .5) / n * TAU)), float2(-.6, -.8)); if (ring > .5) b = lerp(b, facing, .55);
  float line_ = min(abs(far - .5), min(abs(far - .70), abs(far - .88))) * r, edge_ = (.5 - f) / n * TAU * far * r;
  float seam = (1 - saturate(min(line_, ring > .5 ? edge_ : star * r) * cam.z * .8)) * (ring > .5 ? .35 : .20) * seen(4);
  float3 deep = c * c * .35, o = lerp(deep, c * 1.15 + .06, b); o += pow(abs(b), 7) * lerp(float3(1, 1, 1), film(one + view), .35) * .75;
  o = o * (.5 + .6 * fresh) + seam * (c * .6 + .4); o *= lerp(1, .55, saturate((far - .92) * 9));
  // The table is polished flat, so light lies over half of it.
  if (ring == 0) o += .11 * (.5 + c * .5) * smoothstep(-.05, .05, -(p.x * .5 + p.y * .86) / r - .02) * (.5 + .5 * fresh);
  return float4(o * (1 + lit * .25) + lit * .03, k);
}
// A pane of glass, held up against the light. e: how far the nearest edge is, out_: which way it looks.
float3 pane(float2 p, float e, float2 out_, float3 c, float seed, float lit, float fresh) {
  float streak = fbm(turn(p, h1(seed) * 3) * float2(.012, .05) + seed * 7), grain = soft(p * .35 + seed) * .5 + soft(p * 1.1) * .5;
  float glow = .42 + .52 * streak + .10 * (grain - .5) * seen(3); glow *= .48 + .75 * fresh;
  float3 o = c * c * .30 + c * glow; o += pow(saturate(streak * 1.15), 5) * .35;
  float bevel = 1 - saturate(e / 5.5); if (bevel > 0) { float l = dot(out_, normalize(float2(-.55, -.84))); o = lerp(o, c * .25 + saturate(l) * (.55 + c * .6), bevel * .65 * seen(5.5)); }
  return o * (1 + lit * .30) + lit * .03;
}
// Land and sea on a chart: old paper, with grain. It only depends on the place, so parts that lie over each other look like one.
float land(float2 p, float own) { return .84 + .26 * fbm(p * .006 + own * 9) + (h2(floor(p * 1.3)) - .5) * .05 * seen(1) + .05 * soft(p * .12) * own; }
// A plane seen from above, its nose to the right, for a length of 2.
float plane(float2 p, out float fin, out float wing) {
  float y = abs(p.y), body = seg(float2(p.x, y), float2(-.80, 0), float2(.84, 0)) - .088 * (1 - smoothstep(.0, .95, -p.x) * .72) * (1 - smoothstep(.78, 1.0, p.x) * .35);
  float2 w = float2(p.x, y); float sweep = w.x + w.y * .62;                     // wings, swept back
  wing = max(max(abs(sweep - .14) - lerp(.20, .055, saturate(w.y / .88)), w.y - .90), -w.y);
  float tail = max(abs(w.x + w.y * .55 + .76) - lerp(.095, .045, saturate(w.y / .34)), w.y - .34);
  float motor = box(w - float2(.20, .32), float2(.105, .045), .04); fin = max(abs(p.x + .78) - .15, y - .018);
  return min(min(body, max(wing, tail) < 0 ? -.02 : min(wing, tail)), motor);
}

float4 ps(V i) : SV_Target {
  float2 a = i.ab.xy, b = i.ab.zw, c = i.cd.xy, d = i.cd.zw; float kind = i.k.x, what = i.k.y, own = i.k.w, z = cam.z, k = 0, seed = i.k.z * .618 + own;
  float lit = i.s.y, fresh = i.s.w; float3 o = i.c.rgb; float air = 0; // air: how much is light instead of paint
  [branch] if (kind < .5) {
    float2 p = i.d; float sd = box(p, b, c.x); k = saturate(.5 - sd * z);
    if (d.x > 0) k *= saturate(.5 + (sd + d.x) * z);
    [branch] if (what < .5) { o = o * (1 + lit * .5) + lit * .06 * (d.x > 0 ? 3 : 1); }
    else if (what < 1.5) { // paint on canvas
      float n = fbm(p * float2(.018, .16) + seed * 5) * .6 + fbm(p * float2(.11, .02) + seed) * .4, grain = (sin(p.x * 2.6) * sin(p.y * 2.6)) * .025 * seen(2.4);
      float ridge = 1 - saturate(-sd / 2.4); o *= .84 + .32 * n + grain + ridge * .14 * seen(3); o *= .72 + .36 * fresh; o = o * (1 + lit * .20) + lit * .02;
    } else if (what < 2.5) { o = die(p, b, o, frac(seed) * 37 + 1, a + p, lit, fresh); }
    else if (what < 3.5) { // the spine of a book
      float x = p.x / b.x, v = p.y / b.y, round_ = sqrt(saturate(1 - x * x * .93)), cloth = (h2(floor((p + a) / .9)) - .5) * .10 * seen(1.6) + (soft((p + a) * float2(.5, .05)) - .5) * .12;
      float3 foil = lerp(float3(.83, .66, .36), float3(.80, .82, .86), step(.5, h1(seed))); float y = p.y + b.y, e = b.y * 2 - y, bands = own;
      float l = (.30 + .80 * round_) * lerp(1.18, .58, saturate(v * .5 + .5)) * (1 + cloth); o = o * l * (.62 + .55 * fresh) + pow(saturate(1 - abs(x + .42) * 2.1), 3) * .07;
      float strip = 0; if (bands > .5) strip = step(abs(y - 9), .55) + step(abs(e - 9), .55) + step(1.5, bands) * (step(abs(y - 11.4), .35) + step(abs(e - 11.4), .35));
      if (bands > 2.5) strip += step(abs(y - 20), .9) * step(abs(x), .6);
      o = lerp(o, foil * (.35 + .85 * round_) * lerp(1.1, .6, saturate(v * .5 + .5)), saturate(strip) * .8 * seen(1.4)); o *= lerp(1, .45, saturate((abs(x) - .9) * 9)); o = o * (1 + lit * .30) + lit * .03;
    } else if (what < 4.5) { float4 g = gem(p, b.x, d.y, o, frac(seed) * 11, lit, fresh); o = g.rgb; k = g.a; }
    else if (what < 5.5) { // a plane on its stand
      float fin, wing, s = plane(p / b.x, fin, wing), px = b.x * z; k = saturate(.5 - s * px);
      float top = .74 + .26 * saturate(1 - abs(p.y / b.x) / .09) - .18 * step(wing, -.004) * step(.085, abs(p.y / b.x)); float3 body = float3(.80, .83, .87) * top * (.34 + .60 * fresh);
      float flap = step(abs(wing + .035), .006) * seen(b.x * .03); body *= 1 - flap * .3; o = lerp(body, o * (.7 + .5 * fresh), saturate(.5 - fin * px) * .95 + step(p.x / b.x, -.62) * step(abs(p.y / b.x), .09) * .8);
      o = o * (1 + lit * .5) + lit * .05;
    } else if (what < 6.5) { // the head of a note: leaning, hollow when it's long
      float2 q = turn(p, .36) / float2(b.x * .98, b.y * .74); float s = (length(q) - 1) * b.y * .74; k = saturate(.5 - s * z);
      if (own > .5) { float2 h = turn(p, own > 1.5 ? -.9 : .62) / float2(b.x * (own > 1.5 ? .50 : .74), b.y * .36); k *= saturate(.5 + (length(h) - 1) * b.y * .36 * z); }
      o = lerp(o, 1, lit * .5) * (.62 + .45 * fresh);
    } else if (what < 7.5) { // lamps in a row
      float x = p.x / own; float2 q = float2((frac(x) - .5) * own, p.y); float s = length(q); k = saturate(.5 - (s - b.y * .34) * z) + .35 * saturate(1 - s / b.y) * seen(own); k *= step(abs(p.x), b.x); k = lerp(saturate(b.y * .6 / own), k, seen(own * .6)); air = 1;
    } else if (what < 8.5) { // velvet
      float n = fbm((a + p) * .02) * .6 + soft((a + p) * .9) * .25 * seen(2); float2 v = p / b; o *= .62 + .6 * n + .22 * saturate(-v.y - v.x * .4); o *= 1 - .35 * saturate(1 + sd / 9);
    } else if (what < 9.5) { // brushed metal
      o *= .78 + .30 * soft((a + p) * float2(.02, 1.4)) + .22 * saturate(1 + sd * .8) * saturate(-p.y / b.y); o = o * (1 + lit * .6);
    } else if (what < 10.5) { // a strip of light that falls on what's below it
      float y = (p.y + b.y) / (2 * b.y); k *= (1 - y) * (1 - y); air = 1;
    } else if (what > 11.5) { o *= land(a + p, own); }
    else { // squares on the ground, only their lines
      float2 q = abs(frac((a + p) / own) - .5) * own; float s = min(q.x, q.y); k *= saturate(.5 - (s - d.y) * z) * seen(own * .4);
    }
  } else if (kind < 1.5) {
    float2 p = i.d, q[4] = {a, b, c, d}; float e = 1e6; float2 out_ = 0; float way = sign((b.x - a.x) * (c.y - b.y) - (b.y - a.y) * (c.x - b.x));
    [unroll] for (int n = 0; n < 4; n++) { float2 f = q[n], g = q[(n + 1) % 4], w = g - f; float l = length(w); if (l > 1e-3) { float2 m = float2(w.y, -w.x) / l * way; float s = -dot(p - f, m); if (s < e) { e = s; out_ = m; } } }
    k = saturate(.5 + e * z);
    [branch] if (what < .5) { o = o * (1 + lit * .5) + lit * .05; }
    else if (what < 1.5) { o = pane(p - a, e, out_, o, frac(seed) * 9, lit, fresh); }
    else if (what < 2.5) { // a wall with windows. Across from a to b, down from a to d.
      float2 x = b - a, y = d - a; float det = x.x * y.y - x.y * y.x; float2 q2 = p - a, uv = float2(q2.x * y.y - q2.y * y.x, x.x * q2.y - x.y * q2.x) / det, size = float2(length(x), length(y)), at = uv * size;
      float2 step_ = float2(5.4, 7.0), cell = floor(at / step_), f = frac(at / step_); float shown = seen(4.6), on = step(h2(cell + frac(seed) * 91), .10 + .46 * fresh + lit * .25), warm = h2(cell.yx + 3.7);
      float win = step(.20, f.x) * step(f.x, .80) * step(.22, f.y) * step(f.y, .74) * step(5, at.y) * step(at.y, size.y - 7);
      float3 light = lerp(float3(1.0, .74, .42), lerp(float3(.62, .82, 1.0), i.c.rgb * 2.2 + .15, .45), step(.55, warm)) * (.55 + .6 * h2(cell + 11));
      float3 wall = float3(.030, .036, .052) * (own > .5 ? 1.75 : .9) + i.c.rgb * (own > .5 ? .060 : .030); float foot = saturate(1 - (size.y - at.y) / 46); wall += i.c.rgb * foot * foot * .22;
      o = wall + light * lerp((.16 + .46 * fresh) * .46, on * win, shown) * (own > .5 ? 1 : .66); o *= 1 + lit * .5; o += (1 - saturate(at.y * z * .6)) * i.c.rgb * .5;
    } else if (what < 3.5) { // a roof
      float3 roof = float3(.055, .065, .09) + i.c.rgb * lerp(.22, .07, seen(5)); o = roof * (1 + .5 * step(e, 2.2) * seen(2)) + step(.5, h1(seed)) * step(abs(e - 7), .7) * .035 * seen(3); o = o * (1 + lit * .8) + lit * .05 * i.c.rgb; o += (1 - saturate(e * z * .7)) * i.c.rgb * .38;
    } else if (what > 4.5) { o *= land(p, own); }
    else { k *= saturate(.5 - (e - own) * z); o = o * (1 + lit * .5); } // only its edge
  } else if (kind < 2.5) {
    float s = length(i.d) - b.x; k = saturate(.5 - s * z); if (b.y > 0) k = saturate(.5 - (abs(s) - b.y / 2) * z) * min(1, max(b.y * z, .6));
    [branch] if (what > .5 && what < 1.5) { // the wafer itself
      float2 p = i.d; float t = atan2(p.y, p.x), f = length(p) / b.x; float sheen = pow(saturate(.5 + .5 * cos(2 * t + dot(mid.zw, float2(.001, .0014)) + 1.1)), 6) ;
      o = float3(.055, .06, .075) + film(f * .9 + t / TAU * 2 + dot(mid.zw, float2(.0004, .0006))) * (.030 + .10 * sheen * f); float rim = saturate(1 + s / 7); o += rim * (.10 + .22 * sheen); o += (1 - saturate(abs(s + 7) * z)) * .18;
      float2 notch = p - float2(0, b.x); k *= saturate(.5 + (length(notch) - b.x * .018 - 5) * z);
    } else if (what > 1.5) { // frosted ground that fades to its edge
      k = saturate(1 - length(i.d) / b.x); k = k * k * (3 - 2 * k); k *= .8 + .4 * fbm((a + i.d) * own); }
    else o = o * (1 + lit * .5) + lit * .1;
  } else if (kind < 3.5) {
    float f = min(length(i.d) / b.x, 1); k = (1 - f) * (1 - f) * (1 - f) * (1 + lit * .6) + .55 * saturate(1 - f * 5); air = 1;
  } else if (kind < 4.5) {
    float w = max(b.y, .5 / z), s = abs(i.d.y) - w, t = i.d.x, long_ = abs(c.y) * b.x; float cap = (abs(t - .5) - .5) * long_; k = saturate(.5 - s * z) * min(1, b.y * 2 * z + .15) * saturate(.5 - cap * z);
    [branch] if (what > .5) { // a star that moved while the shutter was open
      float2 q = float2(max(cap, 0), i.d.y); float far = length(q) / w, head = lerp(.34, 1, smoothstep(0, .95, t)) * (.92 + .08 * soft(float2(t * long_ * .09 + seed, seed))); float core = saturate(.5 - (length(q) - w) * z) * min(1, b.y * 2 * z + .15);
      k = (core * .92 + .30 * exp(-far * far * .16)) * head * (.42 + .70 * fresh + lit * .5); o = lerp(o, 1, core * (.30 + .25 * fresh + .3 * lit)); air = .8; }
  } else {
    float w = max(d.x, .5 / z); k = saturate(.5 - (abs(i.d.y) - w) * z) * min(1, max(d.x * 2 * z, .35));
    if (own > 0) { float l = length(b - a) + length(c - b); float n = max(round(l / own), 1); float f = frac(i.d.x * n - edge.z * d.y); k *= saturate(.5 - (abs(f - .5) - .27) * own * z); }
    if (what > .5) air = 1;
  }
  float show = i.s.x * smoothstep(0, .5, i.s.z) * edge.w * saturate((i.p.y - screen.z) / max(edge.x, .001)) * saturate((screen.w - i.p.y) / max(edge.y, .001));
  k = saturate(k) * i.c.a * show;
  return float4(max(o, 0) * k, k * (1 - air * .85));
}
