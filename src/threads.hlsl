// Many thin curves and dots in one go. Each is three rows in a list: where it begins and the point it bends towards, where it ends with half
// its width and what it is, and its colour. What it is: 0 a curve, 1 a dot, 2 a star (turned by how much, how many points, how far in it goes
// between them), 3 a glow, 4 a ring (how wide its line is).
Buffer<float4> List : register(t0);
cbuffer C : register(b0) {
  float4 screen; // width, height, and where they fade: from the top, from the bottom
  float4 edge;   // how high those two fades are
};
struct V { float4 p : SV_Position; float2 d : TEXCOORD0; nointerpolation float2 wide : TEXCOORD1; nointerpolation float4 c : COLOR; nointerpolation float3 s : TEXCOORD2; };
V vs(uint v : SV_VertexID, uint n : SV_InstanceID) {
  float4 a = List.Load(n * 3), b = List.Load(n * 3 + 1);
  V o; o.c = List.Load(n * 3 + 2); o.wide = b.zw; o.s = float3(a.z, b.xy);
  float e = b.z + 1, side = (v & 1) ? 1 : -1; float2 at;
  if (b.w > 3.5) e += b.x / 2;
  if (b.w > 0.5) { // a square around it
    o.d = float2(v >= 2 ? e : -e, side * e); at = a.xy + o.d;
  } else {
    float s = (v >> 1) / 20.0; float2 x = lerp(a.xy, a.zw, s), y = lerp(a.zw, b.xy, s), way = y - x;
    way /= max(length(way), 0.0001); at = lerp(x, y, s) + float2(-way.y, way.x) * side * e; o.d = float2(0, side * e);
  }
  o.p = float4(at / screen.xy * float2(2, -2) + float2(-1, 1), 0, 1);
  return o;
}
float4 ps(V i) : SV_Target {
  float far = i.wide.y > 0.5 ? length(i.d) : abs(i.d.y), k;
  if (i.wide.y < 1.5) {
    k = min(saturate(i.wide.x + 0.5 - far), min(1, i.wide.x * 2));
  } else if (i.wide.y < 2.5) { // one point of the star stands for all: its edge goes from the tip to the corner between two points
    float part = 3.14159265 / i.s.y, turn = atan2(i.d.x, -i.d.y) - i.s.x;
    turn = abs(frac(turn / (2 * part) + 0.5) - 0.5) * 2 * part;
    float2 q = far * float2(cos(turn), sin(turn)), tip = float2(i.wide.x, 0);
    float2 way = normalize(i.wide.x * i.s.z * float2(cos(part), sin(part)) - tip), out_ = float2(way.y, -way.x);
    k = saturate(saturate(0.5 - dot(q - tip, out_)) + saturate(0.5 - dot(float2(q.x, -q.y) - tip, out_)) - 1);
  } else if (i.wide.y < 3.5) { // the same light as Gfx::spark
    float d = min(far / i.wide.x, 1);
    k = d < 0.45 ? 1 - 0.64 * d / 0.45 : 0.36 * (1 - (d - 0.45) / 0.55);
  } else {
    k = min(saturate(i.s.y / 2 + 0.5 - abs(far - i.wide.x)), min(1, i.s.y));
  }
  k *= saturate((i.p.y - screen.z) / max(edge.x, 0.001)) * saturate((screen.w - i.p.y) / max(edge.y, 0.001));
  return i.c * k;
}
