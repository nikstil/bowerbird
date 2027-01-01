// Your map as land you move through: every point of the picture looks along a line until it meets the ground. Heights, water, clouds and
// woods come from the map itself. What's smaller than a point of the map is made up on the spot, and the same numbers count in ground.rs.
cbuffer Now : register(b0) {
    float4 Eye;     // where it is: east, south, up; and the time
    float4 Ahead;   // where it looks; how wide
    float4 Side;    // to its right; how high
    float4 Over;    // up from there; the height of the highest peak
    float4 Sun;     // where the light comes from; how dark it is, 0 to 1
    float4 Light;   // its colour; how hazy
    float4 Top;     // the sky above; whether there are storms
    float4 Low;     // the sky at the horizon; how high the map is
    float4 Size;    // the picture; how wide the map is; how many rows its own picture has
    float4 Net;     // how wide a square of the roof is, and how many there are
};
Texture2D Land : register(t0);  // height, water, clouds, woods
Texture2D Skin : register(t1);  // the colours
Texture2D Grain : register(t2); // loose numbers, treetops, soft numbers
Texture2D<float> Roof : register(t3); // in every square, what nothing is higher than
SamplerState Held : register(s0);
SamplerState Round : register(s1);

float4 vs(uint i : SV_VertexID) : SV_Position { return float4(i == 1 ? 3 : -1, i == 2 ? -3 : 1, 0, 1); }

static const float2 Map = float2(Size.z, Low.w);
float soft(float2 p) {
    float2 i = floor(p), f = p - i;
    f = f * f * (3 - 2 * f);
    return Grain.SampleLevel(Round, (i + f + .5) / 256, 0).r;
}
float4 land(float2 p) { return Land.SampleLevel(Held, p / Map, 0); }
// Right where you are the trees make room, and none stand on the beach.
float woods(float4 l, float t) { return l.a * smoothstep(1.6, 9, t) * smoothstep(.016, .05, l.r); }
float crowns(float2 p, float lod) { return Grain.SampleLevel(Round, p / 9.5, lod).g; }
// The height of the ground. Close by it gets rougher than the map knows.
float rough(float2 p, float4 l, float t) {
    float near = saturate(1 - t / 150);
    if (near <= 0) return 0;
    float n = soft(p * .5) * .58 + soft(p * 1.7 + 9) * .28 + soft(p * 5.1 + 31) * .14 - .47;
    float h = n * (.35 + l.r * 5.5) * (1 - l.g);
    return (h + woods(l, t) * (crowns(p, log2(1 + t * .035)) * .44 + soft(p * 13) * .07)) * near;
}
float high(float2 p, float t) {
    float4 l = land(p);
    return l.r * Over.w + rough(p, l, t);
}
float3 normal(float2 p, float t) {
    float e = max(.055, t * .0021);
    float x = high(p + float2(e, 0), t) - high(p - float2(e, 0), t);
    float y = high(p + float2(0, e), t) - high(p - float2(0, e), t);
    return normalize(float3(-x, -y, 2 * e));
}
float puffs(float2 p) {
    p /= 62;
    float n = soft(p) * .5 + soft(p * 2.1 + 3) * .26 + soft(p * 4.3 + 7) * .14 + soft(p * 9.1 + 11) * .1;
    return smoothstep(.47, .78, n);
}
static const float2 Wind = float2(1.9, .7);
float3 heaven(float3 d, bool all) {
    float up = max(d.z, 0);
    float3 c = lerp(Low.rgb, Top.rgb, 1 - exp(-up * 4.2));
    float s = saturate(dot(d, Sun.xyz));
    c += Light.rgb * (pow(s, 6) * .05 + pow(s, 60) * .12) * (1 - up * .5);
    c += Light.rgb * smoothstep(.99962, .99982, s) * lerp(9, 5, Sun.w);
    if (!all) return c;
    if (Sun.w > .01 && d.z > 0) {
        float3 q = d * 210;
        float3 i = floor(q);
        float h = frac(sin(dot(i, float3(127.1, 311.7, 74.7))) * 43758.5453);
        float far = length(frac(q) - .5);
        c += Sun.w * step(.985, h) * smoothstep(.34, .0, far) * (.35 + 2.2 * frac(h * 917)) * saturate(d.z * 5);
    }
    if (d.z > .012 && Eye.z < 205) {
        float2 p = Eye.xy + d.xy / d.z * (215 - Eye.z) + Wind * Eye.w;
        float k = puffs(p), dim = puffs(p + Sun.xy / max(Sun.z, .25) * 9);
        float3 lit = Light.rgb * (.52 - .34 * dim) + lerp(Low.rgb, Top.rgb, .5) * .55;
        c = lerp(c, lit, k * .82 * smoothstep(.012, .14, d.z));
    }
    return c;
}
// How much light gets here past the mountains.
float shade(float3 p, float jump) {
    float lit = 1, t = .25 + jump * .25;
    [loop] for (int i = 0; i < 26; i++) {
        float3 q = p + Sun.xyz * t;
        float h = q.z - land(q.xy).r * Over.w;
        lit = min(lit, .5 + 11 * h / t);
        if (lit < 0 || q.z > Over.w * 1.02) break;
        t += clamp(h * .8, .3, 9);
    }
    lit = saturate(lit);
    return lit * lit * (3 - 2 * lit);
}
// How thick the cloud of a storm is: it towers up in heaps.
float heaps(float3 q, float k, float roof) {
    float2 v = (q.xy + q.z * float2(.5, .3)) / 19 + float2(Eye.w * .05, 0);
    float2 side = float2(q.x + q.y * .8, q.z * 1.5) / 13 - float2(Eye.w * .07, Eye.w * .02);
    float2 fine = float2(q.x * .7 - q.y, q.z * 1.3) / 4.6 + float2(Eye.w * .12, 0);
    float body = soft(v) * .34 + soft(side) * .34 + soft(v * 2.7 + 5) * .14 + soft(fine) * .18;
    float level = q.z / (roof * (.35 + .65 * k));
    return saturate((k * 1.25 + body * 1.35 - .84 - level * level * .7) * 2.1);
}
float3 show(float3 c) {
    c = max(c, 0) * .92;
    c = c * (2.51 * c + .03) / (c * (2.43 * c + .59) + .14);
    return pow(saturate(c), 1 / 2.2);
}
float4 ps(float4 at : SV_Position) : SV_Target {
    float2 s = (at.xy / Size.xy * 2 - 1) * float2(1, -1);
    float3 o = Eye.xyz, d = normalize(Ahead.xyz + Side.xyz * s.x * Ahead.w + Over.xyz * s.y * Side.w);
    float dot_ = Side.w * 2 / Size.y; // how wide a point of the picture is, per step of distance
    float peak = Over.w * 1.06 + 1.5, far = 1500;
    float jump = frac(52.9829189 * frac(dot(at.xy, float2(.06711056, .00583715))));
    float t = .06, was = t, hit = -1;
    [branch] if (o.z > peak) t = d.z < -1e-4 ? (peak - o.z) / d.z : far + 1;
    was = t;
    float2 over_ = 1 / max(abs(d.xy), 1e-5);
    [loop] for (int i = 0; i < 260 && t < far; i++) {
        float3 p = o + d * t;
        if (p.z > peak && d.z > 0) break;
        // Past everything that's lower than the line, in one step.
        float2 cell = floor(p.xy / Net.x);
        float roof = Roof.Load(int3(clamp(cell, 0, Net.yz), 0));
        if (p.z > roof) {
            float2 edge = (d.xy > 0 ? (cell + 1) * Net.x - p.xy : p.xy - cell * Net.x) * over_;
            float go = max(min(edge.x, edge.y), 0) + .004 + t * 1e-5;
            if (d.z < 0) go = min(go, (p.z - roof) / -d.z + .002);
            was = t;
            t += go;
            continue;
        }
        float h = p.z - high(p.xy, t);
        if (h < .0007 * t + .002) {
            // Between the last two steps, where exactly.
            float a = was, b = t;
            [loop] for (int k = 0; k < 6; k++) {
                float m = (a + b) * .5;
                float3 q = o + d * m;
                if (q.z < high(q.xy, m)) b = m; else a = m;
            }
            hit = (a + b) * .5;
            break;
        }
        if (i == 259) hit = t;
        was = t;
        t += max(h * .42, .012 + t * .0021);
    }
    float3 sky = heaven(d, true), c = sky;
    float end = far;
    if (hit > 0) {
        end = hit;
        float3 p = o + d * hit;
        float4 l = land(p.xy);
        float lod = log2(max(hit * dot_ / max(-d.z * .5 + .3, .2) * Size.w / Map.y, 1));
        float3 base = pow(Skin.SampleLevel(Held, p.xy / Map, lod).rgb, 2.2);
        float clouds = 1 - .55 * puffs(p.xy + Sun.xy / max(Sun.z, .2) * (215 - p.z) + Wind * Eye.w) * smoothstep(.05, .3, Sun.z);
        float3 dome = lerp(Low.rgb, Top.rgb, .45);
        // The sea counts fully as water, a river for a third.
        float river = smoothstep(.10, .26, l.g) * step(.02, l.r);
        float wet = max(smoothstep(.35, .62, l.g), river);
        float mix_ = smoothstep(20, 160, hit);
        // Land.
        float3 n = normal(p.xy, hit);
        float fine = soft(p.xy * 2.3) * .4 + soft(p.xy * 7.7) * .28 + soft(p.xy * 19) * .18 + lerp(soft(p.xy * 61), .5, saturate(hit / 14)) * .14;
        float3 skin = base * lerp(.62 + .76 * fine, 1, mix_);
        float grey = dot(base, float3(.3, .5, .2));
        float snow = smoothstep(.42, .7, grey);
        // Blades and pebbles, right at your feet.
        float feet = saturate(1 - hit / 9);
        skin *= lerp(1, .55 + .9 * (soft(p.xy * float2(150, 95)) * .55 + soft(p.xy * 47 + 3) * .45), feet * (1 - snow * .8));
        float3 stone = lerp(grey.xxx, base, .35) * float3(.95, .9, .84) * (.55 + .6 * soft(float2(p.x + p.y, p.z * 4) * 1.3));
        float leaf = woods(l, hit) * saturate(1 - hit / 260);
        skin = lerp(skin, stone, smoothstep(.83, .62, n.z) * (1 - snow * .8) * (1 - max(leaf, l.a * .85)));
        float crown = crowns(p.xy, log2(1 + hit * .035));
        float3 green = base * lerp(float3(1.15, 1.0, .7), float3(.72, .95, .9), soft(p.xy * .8)) * (.3 + 1.1 * crown) * lerp(.72 + .6 * soft(p.xy * 31), 1, mix_);
        skin = lerp(skin, green, leaf);
        float shore = smoothstep(.5, .06, p.z) * (1 - snow) * (1 - wet) * smoothstep(0, .15, l.g + .1);
        skin = lerp(skin, float3(.46, .37, .24) * (.75 + .4 * fine), shore * .7);
        float block = shade(p + n * .05, jump) * clouds;
        float hollow = saturate(.62 + (l.r - Land.SampleLevel(Held, p.xy / Map, 4).r) * 5.5);
        float3 lit = Light.rgb * saturate(dot(n, Sun.xyz)) * block + dome * (.45 + .55 * n.z) * hollow * .95;
        lit += Light.rgb * .05 * saturate(dot(n.xy, -Sun.xy) + .3) * hollow;
        float3 ground = skin * lit + snow * Light.rgb * block * .05 * pow(saturate(dot(reflect(d, n), Sun.xyz)), 12);
        // Water.
        if (wet > .01) {
            float2 a = p.xy * .33, b = p.xy * 1.25;
            float still = 1 / (1 + hit * .035);
            float2 w = float2(soft(a + Eye.w * float2(.22, .13)) - soft(a + 40 + Eye.w * float2(-.16, .2)), soft(a + 80 - Eye.w * float2(.12, .19)) - soft(a + 120 + Eye.w * .17));
            w += .55 * float2(soft(b + Eye.w * float2(.6, -.4)) - soft(b + 50 - Eye.w * .5), soft(b + 90 + Eye.w * .55) - soft(b + 20 - Eye.w * float2(.4, .6)));
            float2 f = p.xy * 4.3;
            float2 g = p.xy * 13;
            w += .2 * float2(soft(g + Eye.w * 1.9) - soft(g + 70 - Eye.w * 1.6), soft(g + 20 - Eye.w * 1.7) - soft(g + 45 + Eye.w * 2)) * saturate(1 - hit / 30);
            w += .3 * float2(soft(f + Eye.w * 1.1) - soft(f + 60 - Eye.w * .9), soft(f + 30 - Eye.w) - soft(f + 99 + Eye.w * 1.2)) * still;
            float3 m = normalize(float3(w * (.03 + .15 * still), 1));
            m = normalize(lerp(m, n, river * .5));
            float3 r = reflect(d, m);
            r.z = abs(r.z);
            float edge = (.025 + .975 * pow(1 - saturate(dot(-d, m)), 5)) * lerp(1, .45, river);
            float glint = pow(saturate(dot(r, Sun.xyz)), lerp(90, 420, still)) * lerp(1.1, 5, still);
            float3 deep = base * (Light.rgb * saturate(Sun.z + .1) * .42 * block + dome * .62);
            float3 sea = lerp(deep, heaven(r, false), edge) + Light.rgb * glint * block;
            float foam = smoothstep(.50, .62, l.g) * smoothstep(.80, .62, l.g) * smoothstep(.36, .7, soft(p.xy * 2.6 + Eye.w * .3) * .6 + soft(p.xy * 7.1 - Eye.w * .4) * .4) * saturate(1 - hit / 120);
            sea = lerp(sea, (Light.rgb * .5 * block + dome) * .8, foam * .7);
            ground = lerp(ground, sea, wet);
        }
        c = ground;
        // The air between.
        float air = 1 - exp(-pow(hit * Light.w, 1.35) * (.55 + .45 * exp(-max(p.z, 0) / 14)));
        float glow = pow(saturate(dot(d, Sun.xyz)), 8);
        c = lerp(c, lerp(Low.rgb, Light.rgb * .42, glow * .35), air);
    }
    // The storms around a walled land: thick cloud that stands higher than the mountains.
    [branch] if (Top.w > .5) {
        float roof = 74, go = end;
        float from = o.z > roof ? (d.z < 0 ? (roof - o.z) / d.z : far) : 0;
        if (d.z > 0) go = min(go, o.z < roof ? (roof - o.z) / d.z : 0);
        go = min(go, 900);
        float through = 1;
        float3 mist = 0;
        float long_ = (go - from) / 34;
        [branch] if (long_ > 0) [loop] for (int j = 0; j < 34 && through > .02; j++) {
            float u = from + (j + jump) * long_;
            float3 q = o + d * u;
            float k = land(q.xy).b;
            if (k < .03) continue;
            float thick = heaps(q, k, roof);
            if (thick <= 0) continue;
            // Lit where there's less of it towards the sun, dark and blue at its foot.
            float open = saturate(thick - heaps(q + Sun.xyz * 5, k, roof) + .32);
            float level = saturate(q.z / roof);
            float stop_ = 1 - exp(-thick * long_ * .16);
            float flash = step(.992, frac(sin(floor(Eye.w * 7) * 91.7 + floor(q.y / 120) * 17.3) * 4375.8)) * 2.6;
            float3 lit = Light.rgb * (.03 + .62 * open * (.25 + level)) + lerp(Low.rgb, Top.rgb, .55) * (.16 + .5 * level) * float3(.8, .92, 1.1) + flash * float3(.55, .66, 1) * open;
            lit = lerp(lit, Low.rgb, 1 - exp(-pow(u * Light.w, 1.35)));
            mist += through * stop_ * lit;
            through *= 1 - stop_;
        }
        c = c * through + mist;
    }
    c = show(c);
    float2 off = s * float2(.72, .6);
    c *= 1 - .24 * smoothstep(.35, 1.1, dot(off, off));
    return float4(c + (jump - .5) / 255, 1);
}
