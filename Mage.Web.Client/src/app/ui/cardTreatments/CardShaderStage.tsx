import { useEffect, useRef, useState, type CSSProperties } from 'react';
import { CardTreatmentOverlay } from './CardTreatmentOverlay';
import type { CardFinish, CardTreatment, ResolvedLayerUrls } from './types';
import styles from './CardShaderStage.module.css';

const FINISH_INDEX: Record<CardFinish, number> = {
  matte: 0,
  foil: 1,
  etched: 2,
  gilded: 3,
  surge: 4,
  galaxy: 5,
  neon: 6,
  lenticular: 7,
  shattered: 8,
  starlight: 9,
  fingerprint: 10,
  oilslick: 11,
  coldfoil: 12,
  confetti: 13,
  goldleaf: 14,
  prismatic: 15,
  ghost: 16,
  halftone: 17,
  prismmosaic: 18,
};

const VERT_SRC = `#version 300 es
in vec2 aPos;
out vec2 vUv;
void main() {
  vUv = vec2(aPos.x * 0.5 + 0.5, 0.5 - aPos.y * 0.5);
  gl_Position = vec4(aPos, 0.0, 1.0);
}
`;

const FRAG_SRC = `#version 300 es
precision highp float;

uniform sampler2D uBase;
uniform sampler2D uFx;
uniform int uHasFx;
uniform int uFinish;
uniform vec2 uTilt;
uniform float uTime;
uniform float uStill;
uniform float uEffectMix;

in vec2 vUv;
out vec4 outColor;

float hash21(vec2 p) {
  p = fract(p * vec2(127.1, 311.7));
  p += dot(p, p + 34.5);
  return fract(p.x * p.y);
}

vec2 hash22(vec2 p) {
  vec3 p3 = fract(vec3(p.xyx) * vec3(0.1031, 0.1030, 0.0973));
  p3 += dot(p3, p3.yzx + 33.33);
  return fract((p3.xx + p3.yz) * p3.zy);
}

float valueNoise(vec2 p) {
  vec2 i = floor(p);
  vec2 f = fract(p);
  vec2 u = f * f * (3.0 - 2.0 * f);
  return mix(
    mix(hash21(i), hash21(i + vec2(1.0, 0.0)), u.x),
    mix(hash21(i + vec2(0.0, 1.0)), hash21(i + vec2(1.0, 1.0)), u.x),
    u.y
  );
}

// Physical thin-film interference spectrum (iridescent petrol / soap-film / prism dispersion)
vec3 thinFilm(float opd) {
  return clamp(0.54 + 0.46 * cos(6.28318 * (opd + vec3(0.0, 0.34, 0.66))), 0.0, 1.0);
}

// Voronoi crystal shards: returns vec4(cellIdHash, edgeDistance, shardNormalXY)
vec4 voronoiShard(vec2 uv, vec2 scale) {
  vec2 p = uv * scale;
  vec2 n = floor(p);
  vec2 f = fract(p);
  float d1 = 8.0;
  float d2 = 8.0;
  vec2 bestId = vec2(0.0);
  for (int j = -1; j <= 1; j++) {
    for (int i = -1; i <= 1; i++) {
      vec2 g = vec2(float(i), float(j));
      vec2 o = hash22(n + g);
      vec2 r = g + o - f;
      float d = dot(r, r);
      if (d < d1) {
        d2 = d1;
        d1 = d;
        bestId = n + g;
      } else if (d < d2) {
        d2 = d;
      }
    }
  }
  float edge = sqrt(d2) - sqrt(d1);
  vec2 rnd = hash22(bestId + 7.3) * 2.0 - 1.0;
  return vec4(hash21(bestId), edge, rnd.x, rnd.y);
}

// Crisp regular hexagon SDF for Confetti Prism flakes
float hexDist(vec2 p) {
  p = abs(p);
  return max(dot(p, normalize(vec2(1.0, 1.73205))), p.x);
}

// Confetti prism layer with per-flake tilt normal and spectral glint
vec3 confettiLayer(vec2 uv, vec2 scale, vec2 tilt, float time, float still) {
  vec2 p = uv * scale;
  vec2 id = floor(p);
  vec2 gv = fract(p) - 0.5;
  float r = hash21(id);
  if (r < 0.62) return vec3(0.0);
  vec2 rnd = hash22(id + 19.4);
  gv -= (rnd - 0.5) * 0.42;
  float ang = rnd.x * 6.28318;
  mat2 rot = mat2(cos(ang), -sin(ang), sin(ang), cos(ang));
  vec2 rp = rot * gv;
  float sz = mix(0.14, 0.27, rnd.y);
  float shape = smoothstep(sz, sz - 0.04, hexDist(rp));
  if (shape <= 0.001) return vec3(0.0);
  vec2 flakeSlope = (hash22(id + 53.1) - 0.5) * 1.65;
  vec3 fn = normalize(vec3(flakeSlope, 1.0));
  vec3 lDir = normalize(vec3(tilt * 1.25 + vec2(-0.15, -0.2), 1.0));
  vec3 vDir = normalize(vec3(tilt * 0.55, 1.0));
  float spec = pow(max(dot(fn, normalize(lDir + vDir)), 0.0), 18.0);
  float shimmer = 0.78 + 0.22 * sin(time * 2.6 + r * 30.0) * (1.0 - still);
  vec3 tint = mix(vec3(0.95, 0.96, 1.0), thinFilm(r * 1.4 + dot(tilt, flakeSlope) * 0.65), 0.72);
  return tint * shape * (0.14 + spec * 1.45) * shimmer;
}

// Repeating 8-point diamond-compass filigree watermark revealed at grazing angles
float compassFiligree(vec2 uv) {
  vec2 p = fract(uv * vec2(6.0, 8.4)) - 0.5;
  float d1 = abs(abs(p.x) + abs(p.y) - 0.34);
  float d2 = abs(max(abs(p.x), abs(p.y)) - 0.24);
  float ring = smoothstep(0.022, 0.006, min(d1, d2));
  float star = smoothstep(0.018, 0.004, min(abs(p.x), abs(p.y))) * smoothstep(0.32, 0.04, length(p));
  return clamp(ring * 0.75 + star * 0.85, 0.0, 1.0);
}

float lumaOf(vec3 c) {
  return dot(c, vec3(0.299, 0.587, 0.114));
}

// Smooth spectral iridescence (subtle pearl-oil shift, never neon candy stripes)
vec3 iridPalette(float t) {
  vec3 a = vec3(0.76, 0.78, 0.82);
  vec3 b = vec3(0.22, 0.18, 0.24);
  vec3 c = vec3(1.0, 1.0, 1.0);
  vec3 d = vec3(0.05, 0.22, 0.42);
  return clamp(a + b * cos(6.28318 * (c * t + d)), 0.0, 1.0);
}

// Energy-conserving reflection blend: bright pixels (like glowing suns) naturally roll off instead of clipping white
vec3 blendReflection(vec3 base, vec3 light, float amount) {
  float headroom = clamp(1.0 - lumaOf(base) * 0.72, 0.14, 1.0);
  return base + light * amount * headroom;
}

// Soft filmic shoulder rolloff so highlights stay silky and never burn to harsh flat white
vec3 softShoulder(vec3 c) {
  vec3 x = max(c, 0.0);
  return (x * (2.2 * x + 0.15)) / (x * (2.2 * x + 0.85) + 0.06);
}

// Edge fade keeps card borders crisp and distortion-free during depth parallax
float borderPin(vec2 uv) {
  vec2 e = smoothstep(0.0, 0.075, uv) * smoothstep(0.0, 0.075, 1.0 - uv);
  return e.x * e.y;
}

// Crisp radial star dot + optional 4-point glint inside each grid cell (avoids 1px aliasing dots!)
float starField(vec2 uv, vec2 scale, float density, float time, float still) {
  vec2 p = uv * scale;
  vec2 id = floor(p);
  vec2 gv = fract(p) - 0.5;
  float r = hash21(id);
  if (r < density) return 0.0;
  vec2 offset = vec2(hash21(id + 13.7), hash21(id + 41.2)) - 0.5;
  gv -= offset * 0.55;
  float d = length(gv);
  float size = mix(0.08, 0.22, fract(r * 37.3));
  float core = smoothstep(size, 0.0, d);
  // 4-point cross flare on the brightest 25% of stars
  float flare = 0.0;
  if (fract(r * 19.1) > 0.72) {
    float hx = smoothstep(0.032, 0.0, abs(gv.y)) * smoothstep(0.36, 0.0, abs(gv.x));
    float hy = smoothstep(0.032, 0.0, abs(gv.x)) * smoothstep(0.36, 0.0, abs(gv.y));
    flare = (hx + hy) * 0.75;
  }
  float twinkle = 0.68 + 0.32 * sin(time * (2.2 + fract(r * 11.0) * 2.0) + r * 40.0) * (1.0 - still);
  return (core + flare) * twinkle;
}

vec4 sampleFx(vec2 uv, vec3 baseCol) {
  if (uHasFx == 1) {
    return texture(uFx, clamp(uv, 0.002, 0.998));
  }
  // Intelligent GPU fallback mask when a card has no baked fx.webp (e.g. Wave 1 Full Art):
  // selectively catches warm/bright highlights and fine details instead of flooding the whole card.
  float l = lumaOf(baseCol);
  float cmax = max(baseCol.r, max(baseCol.g, baseCol.b));
  float cmin = min(baseCol.r, min(baseCol.g, baseCol.b));
  float sat = cmax - cmin;
  float warm = clamp((baseCol.r * 0.65 + baseCol.g * 0.35 - baseCol.b * 0.55) * 1.4, 0.0, 1.0);
  vec2 ep = vec2(0.003, 0.004);
  float gx = lumaOf(texture(uBase, clamp(uv + vec2(ep.x, 0.0), 0.002, 0.998)).rgb)
           - lumaOf(texture(uBase, clamp(uv - vec2(ep.x, 0.0), 0.002, 0.998)).rgb);
  float gy = lumaOf(texture(uBase, clamp(uv + vec2(0.0, ep.y), 0.002, 0.998)).rgb)
           - lumaOf(texture(uBase, clamp(uv - vec2(0.0, ep.y), 0.002, 0.998)).rgb);
  float edge = clamp(length(vec2(gx, gy)) * 5.0, 0.0, 1.0);
  float autoFoil = clamp(smoothstep(0.24, 0.72, l * 0.58 + sat * 0.35 + edge * 0.45), 0.0, 1.0);
  float autoDepth = clamp(0.25 + (1.0 - length((uv - vec2(0.5, 0.45)) * vec2(1.15, 0.95))) * 0.55, 0.0, 1.0);
  float autoEmissive = smoothstep(0.76, 0.96, l);
  float autoMetal = clamp(warm * 0.65 + edge * 0.55, 0.0, 1.0);
  return vec4(autoFoil, autoDepth, autoEmissive, autoMetal);
}

// Parallax Occlusion Mapping (8-step heightfield raymarch) for true 2.5D finishes (lenticular / ghost)
// without single-tap disocclusion ghosting around sharp foreground silhouettes.
vec2 parallaxOcclusionUv(vec2 baseUv, vec2 tilt, float maxShift) {
  if (maxShift <= 0.0001) return baseUv;
  const int STEPS = 8;
  float layerStep = 1.0 / float(STEPS);
  vec2 deltaUv = (tilt * maxShift) / float(STEPS);
  vec2 curUv = clamp(baseUv + tilt * maxShift * 0.5, 0.002, 0.998);
  float curLayer = 1.0;
  float curDepth = texture(uFx, curUv).g;
  vec2 prevUv = curUv;
  float prevDiff = curLayer - curDepth;
  for (int i = 0; i < STEPS; i++) {
    if (curLayer <= curDepth) break;
    prevUv = curUv;
    prevDiff = curLayer - curDepth;
    curUv = clamp(curUv - deltaUv, 0.002, 0.998);
    curLayer -= layerStep;
    curDepth = texture(uFx, curUv).g;
  }
  float afterDiff = curDepth - curLayer;
  float denom = max(afterDiff + prevDiff, 0.0001);
  float weight = clamp(afterDiff / denom, 0.0, 1.0);
  return clamp(mix(curUv, prevUv, weight), 0.002, 0.998);
}

void main() {
  vec4 rawBase = texture(uBase, vUv);

  // Only true 2.5D finishes (lenticular, ghost) displace ink UVs via occlusion-safe POM raymarching.
  // Physical foil/etched/gilded/etc. finishes keep printed ink razor-sharp (zero silhouette ghosting)
  // while still using the depth map for 3D surface normals, specular relief, and foil phase warp.
  float parallaxScale = (uFinish == 7 || uFinish == 16) ? 0.016 : 0.0;
  parallaxScale *= (1.0 - uStill) * borderPin(vUv) * uEffectMix * float(uHasFx);
  vec2 uv = parallaxOcclusionUv(vUv, uTilt, parallaxScale);

  vec4 base = (parallaxScale > 0.0001) ? texture(uBase, uv) : rawBase;
  vec4 fx = sampleFx(uv, base.rgb);
  float depth = fx.g;
  float foilMask = fx.r;
  float emissiveMask = fx.b;
  float metalMask = fx.a;
  float baseLuma = lumaOf(base.rgb);

  // Surface normal derived from depth map for sculptural directional light
  vec2 eps = vec2(0.005, 0.005);
  float dL = sampleFx(uv - vec2(eps.x, 0.0), base.rgb).g;
  float dR = sampleFx(uv + vec2(eps.x, 0.0), base.rgb).g;
  float dU = sampleFx(uv - vec2(0.0, eps.y), base.rgb).g;
  float dD = sampleFx(uv + vec2(0.0, eps.y), base.rgb).g;
  float relief = (uFinish == 7) ? 2.4 : 1.1;
  vec3 normal = normalize(vec3((dL - dR) * relief, (dU - dD) * relief, 1.0));

  vec3 viewDir = normalize(vec3(uTilt * 0.6, 1.0));
  vec3 lightDir = normalize(vec3(uTilt * 1.1 + vec2(-0.18, -0.24), 1.0));
  vec3 halfVec = normalize(lightDir + viewDir);
  float ndotl = max(dot(normal, lightDir), 0.0);
  float specTight = pow(max(dot(normal, halfVec), 0.0), 42.0);
  float specBroad = pow(max(dot(normal, halfVec), 0.0), 9.0);
  float fresnel = pow(1.0 - max(dot(normal, viewDir), 0.0), 2.6);
  float hyp = clamp(length(uTilt), 0.0, 1.0);

  vec3 col = base.rgb;

  if (uFinish == 0) {
    // Matte: uncoated archival cotton cardstock, micro-tooth grain and calm soft lighting
    float paper = (hash21(floor(uv * vec2(480.0, 660.0))) - 0.5) * 0.018;
    float lamp = smoothstep(1.35, 0.0, length(uv - (0.5 + uTilt * 0.36)));
    col = col * (0.955 + lamp * 0.075) + vec3(paper) * 0.55;
  } else if (uFinish == 1) {
    // Traditional MTG Foil: real aluminized silver substrate beneath translucent ink.
    // Single broad sweeping reflection band with delicate low-saturation pearl iridescence (no barber-pole stripes).
    float axis = dot(uv - 0.5, vec2(0.80, 0.60));
    float travel = dot(uTilt, vec2(0.58, 0.36));
    float dist = axis - travel;
    float bandCore = exp(-dist * dist * 26.0);
    float bandSoft = exp(-dist * dist * 4.5);
    float brushed = (hash21(vec2(floor(uv.x * 460.0), floor((uv.y + axis * 0.15) * 44.0))) - 0.5) * 0.07;

    // Subtle pearlescent shift along the band edge, tinted smoothly by viewing angle
    vec3 pearl = mix(vec3(0.92, 0.93, 0.96), iridPalette(axis * 0.65 + travel * 0.8 + (depth - 0.5) * 0.2), 0.42);
    // Dark shadows keep rich ink depth; midtones and metallic areas catch the foil substrate
    float inkWindow = smoothstep(0.04, 0.42, baseLuma) * 0.72 + 0.28;
    float mask = foilMask * inkWindow;

    // Slight metallic contrast deepen outside the highlight lobe, crisp pearlescent sheen inside
    col *= (0.94 + bandSoft * 0.08 * mask);
    vec3 sheenCol = pearl * (bandCore * 0.42 + bandSoft * (0.14 + hyp * 0.14) + specTight * 0.24) + vec3(brushed * bandSoft);
    col = blendReflection(col, sheenCol, mask * 0.82);
  } else if (uFinish == 2) {
    // Etched Foil: ultra-fine metallic sand-grain luster strictly on non-black frame & masked metallic areas
    // (never chunky blocks, never touches the pure black outer border)
    float notBlackBorder = smoothstep(0.06, 0.18, baseLuma);
    vec2 gFine1 = floor((uv + uTilt * 0.014) * vec2(520.0, 720.0));
    vec2 gFine2 = floor((uv - uTilt * 0.018) * vec2(740.0, 1040.0));
    float f1 = smoothstep(0.76, 0.99, hash21(gFine1));
    float f2 = smoothstep(0.80, 0.995, hash21(gFine2));
    float axis = dot(uv - 0.5, vec2(0.76, 0.65)) - dot(uTilt, vec2(0.56, 0.38));
    float lobe = exp(-axis * axis * 6.5);
    float coreBand = exp(-axis * axis * 20.0);
    float mask = clamp(foilMask * 0.92 + metalMask * 0.2, 0.0, 1.0) * notBlackBorder;

    vec3 satinMetal = mix(vec3(0.82, 0.84, 0.88), vec3(0.92, 0.82, 0.62), 0.45 + 0.2 * uv.y);
    // Subtle dark metallic ink depth, silky fine micro-sparkle concentrated inside the light band
    col = mix(col, col * 0.90, mask * 0.45);
    float fineSparkle = (f1 * 0.55 + f2 * 0.75) * (0.15 + lobe * 0.85 + coreBand * 0.45);
    vec3 etchLight = satinMetal * (coreBand * 0.32 + lobe * (0.16 + hyp * 0.14) + fineSparkle * 0.48);
    col = blendReflection(col, etchLight, mask * 0.82);
  } else if (uFinish == 3) {
    // Gilded Raised Spot-Foil: velvety matte card outside mask; restrained raised 24k gold sheen inside mask
    float notBlackBorder = smoothstep(0.05, 0.15, baseLuma);
    float goldMask = ((uHasFx == 1)
      ? smoothstep(0.38, 0.78, foilMask)
      : smoothstep(0.48, 0.82, foilMask * 0.7 + metalMask * 0.55)) * notBlackBorder;

    vec2 me = vec2(0.0035, 0.0035);
    float mL = sampleFx(uv - vec2(me.x, 0.0), base.rgb).r;
    float mR = sampleFx(uv + vec2(me.x, 0.0), base.rgb).r;
    float mU = sampleFx(uv - vec2(0.0, me.y), base.rgb).r;
    float mD = sampleFx(uv + vec2(0.0, me.y), base.rgb).r;
    vec3 embossN = normalize(vec3((mL - mR) * 2.8 + normal.x * 0.4, (mU - mD) * 2.8 + normal.y * 0.4, 1.0));
    float embossSpec = pow(max(dot(embossN, halfVec), 0.0), 40.0);
    float rimEdge = clamp(length(vec2(mL - mR, mU - mD)) * 3.2, 0.0, 1.0);

    float axis = dot(uv - 0.5, vec2(0.84, 0.54)) - dot(uTilt, vec2(0.55, 0.34));
    float goldSweep = exp(-axis * axis * 22.0);
    float goldSoft = exp(-axis * axis * 5.0);

    vec3 antiqueGold = vec3(0.84, 0.67, 0.28);
    vec3 specGold = vec3(0.98, 0.89, 0.58);

    // Preserve the painting's original colors; gold reads as a refined metallic finish & specular glint
    vec3 matteCol = col * (0.96 + ndotl * 0.05);
    vec3 gildedBase = mix(col, col * vec3(1.06, 0.96, 0.76) + antiqueGold * 0.14, 0.38);
    vec3 gildedCol = blendReflection(
      gildedBase,
      antiqueGold * (goldSoft * (0.14 + hyp * 0.12) + rimEdge * 0.22)
        + specGold * (goldSweep * 0.36 + embossSpec * 0.32),
      0.78
    );
    col = mix(matteCol, gildedCol, goldMask);
  } else if (uFinish == 4) {
    // Surge Foil: liquid-platinum S-curve specular waves sculpted smoothly over the 3D depth map
    float warp = depth * 3.4 + sin(uv.y * 5.0 - uv.x * 2.5) * 0.45;
    float phase = dot(uv, vec2(6.5, 4.2)) + warp - dot(uTilt, vec2(4.2, 2.8));
    float wave = pow(0.5 + 0.5 * sin(phase), 5.0);
    float crest = pow(0.5 + 0.5 * sin(phase), 14.0);
    float mask = clamp(foilMask * 0.85 + 0.12, 0.0, 1.0);

    vec3 platinum = mix(vec3(0.82, 0.88, 0.95), iridPalette(phase * 0.08 + 0.15), 0.32);
    col *= 0.94;
    vec3 surgeLight = platinum * (wave * (0.28 + hyp * 0.24) + crest * 0.32 + specTight * 0.2);
    col = blendReflection(col, surgeLight, mask * 0.8);
  } else if (uFinish == 5) {
    // Galaxy Foil: unmistakable Unfinity cosmic starfield with 3-depth parallax glowing stars, 4-point glints & nebula foil
    float bgMask = (uHasFx == 1)
      ? clamp(foilMask * 0.75 + (1.0 - depth) * 0.55 + 0.22, 0.0, 1.0)
      : clamp(1.0 - smoothstep(0.25, 0.82, baseLuma) + 0.28, 0.25, 1.0);

    float sFar  = starField(uv + uTilt * 0.020, vec2(22.0, 31.0), 0.74, uTime, uStill);
    float sMid  = starField(uv + uTilt * 0.048, vec2(34.0, 48.0), 0.78, uTime * 1.2 + 2.0, uStill);
    float sNear = starField(uv + uTilt * 0.082, vec2(15.0, 21.0), 0.84, uTime * 0.9 + 5.0, uStill);

    // Sweeping cosmic nebula holo foil band
    float axis = dot(uv - 0.5, vec2(0.72, 0.69)) - dot(uTilt, vec2(0.55, 0.42));
    float nebBand = exp(-axis * axis * 3.8);
    vec3 nebula = mix(vec3(0.28, 0.56, 0.98), vec3(0.72, 0.36, 0.96), 0.5 + 0.5 * sin(uv.x * 4.5 + uv.y * 3.0 + uTilt.x * 2.0));
    vec3 nebSheen = nebula * (nebBand * (0.34 + hyp * 0.24) + specBroad * 0.22);

    vec3 stars = vec3(0.78, 0.90, 1.0) * sFar * 0.85
               + vec3(1.0, 0.92, 0.76) * sMid * 1.05
               + vec3(0.88, 0.84, 1.0) * sNear * 1.25;

    col = mix(col, col * 0.88, bgMask * 0.32);
    col = blendReflection(col, nebSheen + stars * (0.72 + nebBand * 0.65), bgMask * 0.96);
  } else if (uFinish == 6) {
    // Living Ink / Neon: moody contrast + 5-tap shader bloom halo strictly around the emissive mask
    float pulse = 0.80 + 0.20 * sin(uTime * 2.0) * (1.0 - uStill);
    vec2 be = vec2(0.011, 0.008);
    float e0 = emissiveMask;
    float eBloom = (
      e0 * 2.0
      + sampleFx(uv + vec2(be.x, 0.0), base.rgb).b
      + sampleFx(uv - vec2(be.x, 0.0), base.rgb).b
      + sampleFx(uv + vec2(0.0, be.y), base.rgb).b
      + sampleFx(uv - vec2(0.0, be.y), base.rgb).b
    ) / 6.0;
    float mask = (uHasFx == 1) ? clamp(e0 * 0.85 + eBloom * 0.55, 0.0, 1.0) : smoothstep(0.72, 0.95, baseLuma);

    // Enrich shadow mood slightly so illuminated ink feels genuinely self-lit
    col = mix(col * 0.90, col, mask);
    vec3 glowColor = normalize(base.rgb + vec3(0.06, 0.08, 0.10)) * 1.15;
    col = blendReflection(col, glowColor * (mask * 0.55 * pulse + eBloom * 0.25), 0.85);
  } else if (uFinish == 7) {
    // Depth-Relit 2.5D Lenticular: sculptural 3-point museum relighting + cool opposite rim light
    vec3 rimDir = normalize(vec3(-uTilt * 0.9 + vec2(0.35, 0.25), 0.7));
    float rimLight = pow(max(dot(normal, rimDir), 0.0), 4.0) * fresnel;
    float keyLight = 0.86 + ndotl * 0.24;
    col *= keyLight;
    vec3 warmSpec = vec3(1.0, 0.96, 0.88) * specTight * 0.34;
    vec3 coolRim = vec3(0.72, 0.86, 1.0) * rimLight * 0.42;
    col = blendReflection(col, warmSpec + coolRim, 0.45 + foilMask * 0.55);
  } else if (uFinish == 8) {
    // Shattered Ice / Cracked Glass: Voronoi crystalline facets with individual 3D normals and prismatic seam glints
    float notBlackBorder = smoothstep(0.05, 0.16, baseLuma);
    vec4 v1 = voronoiShard(uv + vec2(depth * 0.015), vec2(9.0, 12.6));
    vec4 v2 = voronoiShard(uv * 1.04 + vec2(0.37, 0.19), vec2(16.0, 22.4));
    vec3 fn1 = normalize(vec3(v1.zw * 0.72 + normal.xy * 0.45, 1.0));
    vec3 fn2 = normalize(vec3(v2.zw * 0.55, 1.0));
    float fSpec1 = pow(max(dot(fn1, halfVec), 0.0), 28.0);
    float fSpec2 = pow(max(dot(fn2, halfVec), 0.0), 40.0);
    float crackLine = smoothstep(0.055, 0.008, v1.y) * 0.72 + smoothstep(0.045, 0.006, v2.y) * 0.35;
    vec3 shardHue = mix(vec3(0.84, 0.93, 1.0), thinFilm(v1.x * 0.9 + dot(uTilt, v1.zw) * 0.65), 0.52);
    float mask = clamp(foilMask * 0.78 + 0.24, 0.0, 1.0) * notBlackBorder;
    vec3 iceLight = shardHue * (fSpec1 * 0.62 + fSpec2 * 0.45) + vec3(0.90, 0.96, 1.0) * crackLine * (0.20 + hyp * 0.38);
    col = blendReflection(col, iceLight, mask * 0.88);
  } else if (uFinish == 9) {
    // Starlight Cross-Weave (Yu-Gi-Oh! Starlight / QCSR): dual-axis micro-etched diffraction grid + perpendicular rays
    float notBlackBorder = smoothstep(0.05, 0.15, baseLuma);
    float gx = pow(0.5 + 0.5 * sin(uv.x * 680.0 + uTilt.x * 16.0), 6.0);
    float gy = pow(0.5 + 0.5 * sin(uv.y * 940.0 + uTilt.y * 16.0), 6.0);
    float hRay = exp(-pow((uv.y - (0.5 + uTilt.y * 0.42)) * 9.0, 2.0));
    float vRay = exp(-pow((uv.x - (0.5 + uTilt.x * 0.42)) * 9.0, 2.0));
    float crossRay = hRay * (0.35 + gx * 0.95) + vRay * (0.35 + gy * 0.95);
    float starBurst = starField(uv + uTilt * 0.03, vec2(26.0, 36.0), 0.86, uTime * 1.4, uStill);
    vec3 diffCol = mix(vec3(0.92, 0.95, 1.0), thinFilm(uv.x * 0.7 + uv.y * 0.5 + dot(uTilt, vec2(0.8, 0.7))), 0.62);
    float mask = clamp(foilMask * 0.75 + 0.28, 0.0, 1.0) * notBlackBorder;
    vec3 starLight = diffCol * (crossRay * (0.32 + hyp * 0.22) + (gx * gy) * 0.42) + vec3(1.0, 0.98, 0.92) * starBurst * 0.85;
    col = blendReflection(col, starLight, mask * 0.84);
  } else if (uFinish == 10) {
    // SIR Engraved Texture (Pokemon Special Illustration Rare): topographic contour foil grooves following depth contours
    float notBlackBorder = smoothstep(0.05, 0.15, baseLuma);
    float flow = valueNoise(uv * vec2(8.0, 11.0)) * 0.35;
    float contour = depth * 64.0 + flow * 6.0 + length(uv - vec2(0.5, 0.38)) * 18.0;
    float ridge = sin(contour);
    float ridgeGrad = cos(contour);
    vec3 ridgeN = normalize(vec3(normal.x * 1.4 + ridgeGrad * 0.42, normal.y * 1.4 - ridgeGrad * 0.34, 1.0));
    float aniso = pow(max(dot(ridgeN, halfVec), 0.0), 26.0);
    float axis = dot(uv - 0.5, vec2(0.74, 0.67)) - dot(uTilt, vec2(0.56, 0.42));
    float sweep = exp(-axis * axis * 7.5);
    vec3 sirTint = mix(vec3(0.90, 0.93, 0.98), thinFilm(depth * 1.1 + axis * 0.55 + uTilt.x * 0.45), 0.58);
    float grooveLine = smoothstep(0.45, 0.95, abs(ridge));
    float mask = clamp(foilMask * 0.72 + 0.30, 0.0, 1.0) * notBlackBorder;
    col *= (0.95 + ridge * 0.04 * mask);
    vec3 sirLight = sirTint * (aniso * 0.48 + sweep * grooveLine * (0.26 + hyp * 0.20));
    col = blendReflection(col, sirLight, mask * 0.85);
  } else if (uFinish == 11) {
    // Phyrexian Oil Slick: pitch-obsidian matte shadows + raised thin-film petrol rainbow interference on reliefs
    float reliefEdge = clamp(length(vec2(dL - dR, dU - dD)) * 6.5, 0.0, 1.0);
    float oilMask = clamp(smoothstep(0.28, 0.75, foilMask) * 0.88 + reliefEdge * 0.65, 0.0, 1.0);
    float opd = dot(normal, viewDir) * 1.6 + dot(uv - 0.5, vec2(0.8, 0.6)) * 0.7 + dot(uTilt, vec2(0.7, 0.5));
    vec3 petrol = thinFilm(opd) * vec3(0.85, 1.0, 1.05);
    float oilSpec = pow(max(dot(normal, halfVec), 0.0), 34.0);
    // Deepen non-masked regions into velvety obsidian oil ink
    vec3 obsidian = col * vec3(0.74, 0.75, 0.80);
    vec3 raised = mix(col * 0.92, col * 0.78 + petrol * 0.24, oilMask * 0.45);
    col = mix(obsidian, raised, oilMask);
    vec3 oilLight = petrol * (fresnel * 0.58 + oilSpec * 0.68 + reliefEdge * 0.28);
    col = blendReflection(col, oilLight, oilMask * 0.92);
  } else if (uFinish == 12) {
    // Cold Foil Mirror-Metal (Flesh & Blood): dead-matte paper outside mask, liquid brushed chrome strictly inside mask
    float notBlackBorder = smoothstep(0.05, 0.14, baseLuma);
    float coldMask = ((uHasFx == 1)
      ? smoothstep(0.32, 0.72, foilMask)
      : smoothstep(0.42, 0.78, foilMask * 0.65 + metalMask * 0.60)) * notBlackBorder;
    float brush = (valueNoise(vec2(uv.x * 260.0, uv.y * 28.0)) - 0.5) * 0.14;
    vec3 envRefl = mix(vec3(0.58, 0.66, 0.78), vec3(0.96, 0.97, 1.0), smoothstep(-0.3, 0.55, reflect(-viewDir, normal).y + uTilt.y * 0.5));
    float mirrorSpec = pow(max(dot(normal, halfVec), 0.0), 96.0);
    float axis = dot(uv - 0.5, vec2(0.85, 0.52)) - dot(uTilt, vec2(0.62, 0.36));
    float chromeBand = exp(-axis * axis * 34.0);
    vec3 mattePart = col * (0.95 + ndotl * 0.04);
    vec3 chromeBase = mix(col, mix(col, envRefl, 0.36) * 1.08 + vec3(brush), 0.55);
    vec3 chromeLit = blendReflection(chromeBase, envRefl * (chromeBand * 0.52 + mirrorSpec * 0.68 + fresnel * 0.24), 0.90);
    col = mix(mattePart, chromeLit, coldMask);
  } else if (uFinish == 13) {
    // Confetti Prism: 3-depth parallax suspended holographic hex flakes flashing cleanly into reflection cones
    float notBlackBorder = smoothstep(0.05, 0.15, baseLuma);
    vec3 cFar  = confettiLayer(uv + uTilt * 0.018, vec2(15.0, 21.0), uTilt, uTime, uStill) * 0.65;
    vec3 cMid  = confettiLayer(uv + uTilt * 0.042 + vec2(0.31, 0.17), vec2(22.0, 31.0), uTilt, uTime * 1.15, uStill) * 0.85;
    vec3 cNear = confettiLayer(uv + uTilt * 0.072 + vec2(0.63, 0.41), vec2(11.0, 15.5), uTilt, uTime * 0.9, uStill) * 1.0;
    float axis = dot(uv - 0.5, vec2(0.75, 0.66)) - dot(uTilt, vec2(0.54, 0.40));
    float lacquer = exp(-axis * axis * 12.0) * 0.16;
    float mask = clamp(foilMask * 0.70 + 0.34, 0.0, 1.0) * notBlackBorder;
    col = blendReflection(col, (cFar + cMid + cNear) * 0.72 + vec3(0.95, 0.97, 1.0) * lacquer, mask * 0.92);
  } else if (uFinish == 14) {
    // Kintsugi / Raised Gold-Leaf Relief: hand-beaten crinkled antique gold + gleaming gold veins along depth seams
    float notBlackBorder = smoothstep(0.05, 0.15, baseLuma);
    float n1 = valueNoise(uv * vec2(48.0, 68.0));
    float n2 = valueNoise(uv * vec2(110.0, 154.0));
    float crinkle = n1 * 0.65 + n2 * 0.35;
    vec3 leafN = normalize(vec3((n1 - 0.5) * 0.9 + normal.x * 0.9, (n2 - 0.5) * 0.9 + normal.y * 0.9, 1.0));
    float leafSpec = pow(max(dot(leafN, halfVec), 0.0), 32.0);
    // Kintsugi gold seams traced directly along depth discontinuities and mask edges
    float depthSeam = smoothstep(0.025, 0.095, length(vec2(dL - dR, dU - dD)));
    float goldArea = clamp(smoothstep(0.34, 0.76, foilMask) * 0.85 + depthSeam * 0.92, 0.0, 1.0) * notBlackBorder;
    vec3 deepGold = vec3(0.78, 0.58, 0.18);
    vec3 brightGold = vec3(1.0, 0.90, 0.52);
    float axis = dot(uv - 0.5, vec2(0.82, 0.57)) - dot(uTilt, vec2(0.55, 0.38));
    float sweep = exp(-axis * axis * 14.0);
    vec3 kintsugiCol = mix(col, col * vec3(1.04, 0.94, 0.72) + deepGold * (0.18 + crinkle * 0.14), goldArea * 0.52);
    vec3 leafLight = deepGold * (sweep * 0.22 + depthSeam * 0.26) + brightGold * (leafSpec * 0.55 + sweep * crinkle * 0.28);
    col = blendReflection(kintsugiCol, leafLight, goldArea * 0.88);
  } else if (uFinish == 15) {
    // Enchanted Prism (Lorcana Enchanted / Stained Glass): jewel glass caustics + grazing-angle compass filigree watermark
    float notBlackBorder = smoothstep(0.05, 0.15, baseLuma);
    float filigree = compassFiligree(uv + uTilt * 0.015);
    float caust1 = valueNoise(uv * vec2(10.0, 14.0) + uTilt * 1.4);
    float caust2 = valueNoise(uv * vec2(18.0, 25.0) - uTilt * 1.1 + vec2(caust1 * 1.8));
    float caustic = pow(clamp(1.0 - abs(caust2 - 0.5) * 3.4, 0.0, 1.0), 2.6);
    float axis = dot(uv - 0.5, vec2(0.72, 0.69)) - dot(uTilt, vec2(0.58, 0.44));
    float prismBand = exp(-axis * axis * 5.0);
    vec3 jewel = thinFilm(axis * 0.55 + caust1 * 0.6 + dot(uTilt, vec2(0.4, 0.5)));
    float mask = clamp(foilMask * 0.74 + 0.28, 0.0, 1.0) * notBlackBorder;
    float watermarkVis = filigree * (0.14 + prismBand * 0.42 + fresnel * 0.55);
    vec3 prismLight = jewel * (caustic * 0.36 + prismBand * (0.20 + hyp * 0.16) + watermarkVis * 0.52);
    col = blendReflection(col, prismLight, mask * 0.86);
  } else if (uFinish == 16) {
    // Ghost Relief (Yu-Gi-Oh! Ghost Rare): desaturated silver-alabaster relief that reveals spectral phantom hue on tilt
    float notBlackBorder = smoothstep(0.05, 0.15, baseLuma);
    vec3 alabaster = vec3(baseLuma) * vec3(0.92, 0.96, 1.04);
    float reliefShade = clamp(0.72 + dot(normal, lightDir) * 0.42, 0.45, 1.28);
    // Straight-on looks like an ethereal silver sculpture; tilting shifts iridescent phantom color back out of depth
    float tiltReveal = smoothstep(0.08, 0.72, hyp);
    vec3 spectral = thinFilm(depth * 1.35 + dot(normal.xy, uTilt) * 1.4 + 0.2);
    vec3 ghostBase = mix(alabaster * reliefShade, mix(col, spectral * (0.45 + baseLuma * 0.65), 0.48), tiltReveal * 0.72);
    col = mix(col, ghostBase, notBlackBorder * 0.88);
    vec3 rimGhost = mix(vec3(0.84, 0.94, 1.0), spectral, 0.55) * (specTight * 0.42 + fresnel * 0.48);
    col = blendReflection(col, rimGhost, notBlackBorder * 0.85);
  } else if (uFinish == 17) {
    // Comic Halftone / Ben-Day Foil: angled print dots + bold ink edge outline + silver-chrome comic flashes
    float notBlackBorder = smoothstep(0.05, 0.15, baseLuma);
    float ang = 0.5236; // 30 deg classic comic screen angle
    mat2 rot = mat2(cos(ang), -sin(ang), sin(ang), cos(ang));
    vec2 dp = fract(rot * (uv * vec2(110.0, 154.0))) - 0.5;
    float dotDist = length(dp);
    float dotRadius = mix(0.38, 0.12, clamp(baseLuma, 0.0, 1.0));
    float halftonePattern = smoothstep(dotRadius + 0.06, dotRadius - 0.06, dotDist);
    // Bold comic ink edge contour from luminance gradient
    vec2 ke = vec2(0.0028, 0.0038);
    float lx = lumaOf(texture(uBase, clamp(uv + vec2(ke.x, 0.0), 0.002, 0.998)).rgb)
             - lumaOf(texture(uBase, clamp(uv - vec2(ke.x, 0.0), 0.002, 0.998)).rgb);
    float ly = lumaOf(texture(uBase, clamp(uv + vec2(0.0, ke.y), 0.002, 0.998)).rgb)
             - lumaOf(texture(uBase, clamp(uv - vec2(0.0, ke.y), 0.002, 0.998)).rgb);
    float inkEdge = smoothstep(0.14, 0.34, length(vec2(lx, ly)));
    // Apply subtle vintage Ben-Day print screen and crisp comic ink linework inside non-black regions
    vec3 comicCol = col * mix(1.0, 0.88 + (1.0 - halftonePattern) * 0.16, notBlackBorder * 0.55);
    comicCol = mix(comicCol, comicCol * 0.35, inkEdge * notBlackBorder * 0.42);
    // Punchy metallic silver-foil comic variant flash on masked highlights
    float axis = dot(uv - 0.5, vec2(0.86, 0.50)) - dot(uTilt, vec2(0.60, 0.36));
    float comicBand = exp(-axis * axis * 24.0);
    float dotGlint = (1.0 - halftonePattern) * comicBand;
    float mask = clamp(foilMask * 0.82 + smoothstep(0.55, 0.90, baseLuma) * 0.35, 0.0, 1.0) * notBlackBorder;
    vec3 chromeFlash = mix(vec3(0.96, 0.97, 1.0), iridPalette(axis * 0.8 + 0.25), 0.35);
    col = blendReflection(comicCol, chromeFlash * (dotGlint * 0.55 + specTight * 0.30), mask * 0.82);
  } else if (uFinish == 18) {
    // Radial Prism Mosaic (SAR Secret): concentric radial diffraction rings + sparkling square mosaic tiles
    float notBlackBorder = smoothstep(0.05, 0.15, baseLuma);
    vec2 centered = (uv - vec2(0.5, 0.45)) * vec2(1.0, 1.38);
    float dist = length(centered);
    float angle = atan(centered.y, centered.x);
    // Concentric finely embossed radial rings + radial sunbeam sweep
    float rings = 0.5 + 0.5 * sin(dist * 155.0 - dot(uTilt, centered) * 14.0);
    float ringSpec = pow(rings, 3.0);
    float radialRay = pow(0.5 + 0.5 * cos(angle * 2.0 - atan(uTilt.y + 0.001, uTilt.x + 0.001) * 2.0), 4.0);
    // Sparkling square pixel-prism mosaic grid (each tile flashes at its own tilt cone)
    vec2 tileUv = uv * vec2(26.0, 36.0);
    vec2 tileId = floor(tileUv);
    vec2 tileLocal = fract(tileUv) - 0.5;
    float tileBox = smoothstep(0.49, 0.41, max(abs(tileLocal.x), abs(tileLocal.y)));
    float tr = hash21(tileId + 3.1);
    vec2 tSlope = (hash22(tileId + 29.7) - 0.5) * 1.9;
    vec3 tn = normalize(vec3(tSlope, 1.0));
    float tileSpec = pow(max(dot(tn, halfVec), 0.0), 14.0) * step(0.42, tr);
    // Physical radial thin-film rainbow spectrum centered on the focal point
    vec3 ringSpectrum = thinFilm(dist * 1.85 + angle * 0.16 + dot(uTilt, vec2(0.65, 0.55)));
    vec3 tileSpectrum = thinFilm(tr * 1.4 + dot(uTilt, tSlope) * 0.8 + dist * 0.8);
    float mask = clamp(foilMask * 0.72 + 0.32, 0.0, 1.0) * notBlackBorder;
    col *= (0.94 + ringSpec * 0.08 * mask);
    vec3 sarLight = ringSpectrum * (ringSpec * 0.30 + radialRay * 0.24 + specBroad * 0.16)
                  + tileSpectrum * (tileBox * tileSpec * (0.68 + hyp * 0.45));
    col = blendReflection(col, sarLight, mask * 0.90);
  }

  // Gentle highlight protection on all non-matte finishes so bright art never clips harsh white
  if (uFinish != 0) {
    vec3 rolled = softShoulder(col);
    col = mix(col, rolled, smoothstep(0.76, 1.15, lumaOf(col)) * 0.55);
  }

  col = mix(rawBase.rgb, col, uEffectMix);
  outColor = vec4(clamp(col, 0.0, 1.0), base.a);
}
`;

function compileShader(gl: WebGL2RenderingContext, type: number, source: string): WebGLShader | null {
  const shader = gl.createShader(type);
  if (!shader) return null;
  gl.shaderSource(shader, source);
  gl.compileShader(shader);
  if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) {
    gl.deleteShader(shader);
    return null;
  }
  return shader;
}

function loadTexture(gl: WebGL2RenderingContext, url: string, unit: number, onReady: () => void): { tex: WebGLTexture; cancel: () => void } {
  const tex = gl.createTexture()!;
  gl.activeTexture(gl.TEXTURE0 + unit);
  gl.bindTexture(gl.TEXTURE_2D, tex);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
  gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, 1, 1, 0, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array([14, 18, 16, 255]));

  let cancelled = false;
  let uploaded = false;
  const img = new Image();
  img.crossOrigin = 'anonymous';
  const upload = () => {
    if (cancelled || uploaded) return;
    uploaded = true;
    gl.activeTexture(gl.TEXTURE0 + unit);
    gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, img);
    onReady();
  };
  img.onload = upload;
  img.src = url;
  // Already decoded in browser memory cache: upload synchronously so WebGL2 paints on the first frame
  if (img.complete && img.naturalWidth > 0) upload();
  return {
    tex,
    cancel: () => {
      cancelled = true;
    },
  };
}

export interface CardShaderStageProps {
  art: string;
  alt: string;
  treatment: CardTreatment;
  finish: CardFinish;
  layers?: ResolvedLayerUrls;
  /** Pointer / tilt vector (-1..1) updated continuously via ref to avoid React re-renders per frame. */
  tiltRef: { current: { x: number; y: number } };
  /** When true, fans the separated layers apart along Z in 3D space ("Loupe / Exploded Layers"). */
  exploded?: boolean;
  still?: boolean;
  locked?: boolean;
}

/**
 * Tier-2 Hero Card Stage for ItemShowcase, CardDetail, and the Atelier Lab.
 * Combines a real WebGL2 depth-parallax + normal-mapped PBR finish shader with multi-plane 3D CSS
 * Diorama/Pop-Out separation (supporting up to 5 physical depth planes from Nano Banana 3) and
 * an interactive Exploded Layer Inspector.
 */
export function CardShaderStage({
  art,
  alt,
  treatment,
  finish,
  layers,
  tiltRef,
  exploded = false,
  still = false,
  locked = false,
}: CardShaderStageProps) {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const [webglReady, setWebglReady] = useState(false);
  const [webglFailed, setWebglFailed] = useState(false);

  const hasMultiPlane = Boolean(layers?.bg && layers?.frame && layers?.fg);
  const hasPopoutFg = Boolean(layers?.fg);
  const useLayeredPlanes = hasMultiPlane || (exploded && (hasPopoutFg || Boolean(layers?.mg) || Boolean(layers?.vfx) || Boolean(layers?.fx) || Boolean(layers?.foilMask)));
  const useWebgl = !locked && !useLayeredPlanes;

  useEffect(() => {
    if (!useWebgl) {
      setWebglReady(false);
      return;
    }
    const canvas = canvasRef.current;
    if (!canvas) return;
    let gl: WebGL2RenderingContext | null = null;
    try {
      gl = canvas.getContext('webgl2', { alpha: true, antialias: true, premultipliedAlpha: false });
    } catch {
      gl = null;
    }
    if (!gl) {
      setWebglReady(false);
      setWebglFailed(true);
      return;
    }

    const vert = compileShader(gl, gl.VERTEX_SHADER, VERT_SRC);
    const frag = compileShader(gl, gl.FRAGMENT_SHADER, FRAG_SRC);
    if (!vert || !frag) {
      setWebglReady(false);
      setWebglFailed(true);
      return;
    }
    const program = gl.createProgram()!;
    gl.attachShader(program, vert);
    gl.attachShader(program, frag);
    gl.linkProgram(program);
    if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
      setWebglReady(false);
      setWebglFailed(true);
      return;
    }

    const buf = gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, buf);
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]), gl.STATIC_DRAW);
    const posLoc = gl.getAttribLocation(program, 'aPos');
    gl.enableVertexAttribArray(posLoc);
    gl.vertexAttribPointer(posLoc, 2, gl.FLOAT, false, 0, 0);

    const uBase = gl.getUniformLocation(program, 'uBase');
    const uFx = gl.getUniformLocation(program, 'uFx');
    const uHasFx = gl.getUniformLocation(program, 'uHasFx');
    const uFinish = gl.getUniformLocation(program, 'uFinish');
    const uTilt = gl.getUniformLocation(program, 'uTilt');
    const uTime = gl.getUniformLocation(program, 'uTime');
    const uStill = gl.getUniformLocation(program, 'uStill');
    const uEffectMix = gl.getUniformLocation(program, 'uEffectMix');

    let baseReady = false;
    let fxReady = !layers?.fx;
    let markedReady = false;
    let readyAt = -1;
    const baseTex = loadTexture(gl, art, 0, () => {
      baseReady = true;
    });
    const fxTex = layers?.fx
      ? loadTexture(gl, layers.fx, 1, () => {
          fxReady = true;
        })
      : null;

    let raf = 0;
    let disposed = false;
    const started = performance.now();
    let cachedCssWidth = canvas.clientWidth;
    let cachedCssHeight = canvas.clientHeight;
    const resizeObserver = typeof ResizeObserver !== 'undefined'
      ? new ResizeObserver((entries) => {
          const entry = entries[0];
          if (!entry) return;
          cachedCssWidth = entry.contentRect.width;
          cachedCssHeight = entry.contentRect.height;
        })
      : null;
    resizeObserver?.observe(canvas);

    const draw = (now: number) => {
      raf = 0;
      if (!gl || disposed) return;
      if (typeof document !== 'undefined' && document.hidden) return;
      const dpr = Math.min(2, window.devicePixelRatio || 1);
      const w = Math.max(1, Math.round(cachedCssWidth * dpr));
      const h = Math.max(1, Math.round(cachedCssHeight * dpr));
      if (canvas.width !== w || canvas.height !== h) {
        canvas.width = w;
        canvas.height = h;
      }
      let mixProgress = 1;
      if (baseReady && fxReady) {
        if (readyAt < 0) readyAt = now;
        mixProgress = still ? 1 : Math.min(1, (now - readyAt) / 480);
        const easedMix = 1 - (1 - mixProgress) ** 3;
        gl.viewport(0, 0, w, h);
        gl.useProgram(program);
        gl.uniform1i(uBase, 0);
        gl.uniform1i(uFx, 1);
        gl.uniform1i(uHasFx, layers?.fx ? 1 : 0);
        gl.uniform1i(uFinish, FINISH_INDEX[finish] ?? 0);
        gl.uniform2f(uTilt, tiltRef.current.x, tiltRef.current.y);
        gl.uniform1f(uTime, (now - started) / 1000);
        gl.uniform1f(uStill, still ? 1.0 : 0.0);
        gl.uniform1f(uEffectMix, easedMix);
        gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
        if (!markedReady) {
          markedReady = true;
          setWebglReady(true);
        }
      }
      if (!still || !markedReady || mixProgress < 1) raf = requestAnimationFrame(draw);
    };

    const onVisibility = () => {
      if (disposed) return;
      if (document.hidden) {
        if (raf) {
          cancelAnimationFrame(raf);
          raf = 0;
        }
      } else if (!raf && (!still || !markedReady)) {
        raf = requestAnimationFrame(draw);
      }
    };
    if (typeof document !== 'undefined') {
      document.addEventListener('visibilitychange', onVisibility);
    }

    if (typeof document === 'undefined' || !document.hidden) {
      raf = requestAnimationFrame(draw);
    }

    return () => {
      disposed = true;
      cancelAnimationFrame(raf);
      resizeObserver?.disconnect();
      if (typeof document !== 'undefined') {
        document.removeEventListener('visibilitychange', onVisibility);
      }
      baseTex.cancel();
      fxTex?.cancel();
      gl?.deleteTexture(baseTex.tex);
      if (fxTex) gl?.deleteTexture(fxTex.tex);
      gl?.deleteBuffer(buf);
      gl?.deleteProgram(program);
      gl?.deleteShader(vert);
      gl?.deleteShader(frag);
      gl?.getExtension?.('WEBGL_lose_context')?.loseContext();
    };
  }, [art, finish, layers?.fx, still, tiltRef, useWebgl]);

  const bleedPct = `${((layers?.popoutBleed ?? 0.08) * 100).toFixed(2)}%`;

  if (useLayeredPlanes) {
    const bgFinishLayers = layers?.fg ? { ...layers, foilMask: undefined } : layers;
    return (
      <div className={[styles.diorama, exploded ? styles.exploded : ''].join(' ')} data-treatment={treatment}>
        <div className={styles.dioramaClip}>
          {layers?.bg ? (
            <div className={`${styles.plane} ${styles.planeBg}`}>
              <img src={layers.bg} alt="" draggable={false} />
              {!exploded && finish !== 'matte' && finish !== 'gilded' && (
                <CardTreatmentOverlay finish={finish} layers={bgFinishLayers} inheritLight />
              )}
              {exploded && <span className={styles.planeTag}>Background</span>}
            </div>
          ) : (
            <div className={`${styles.plane} ${styles.planeBg}`}>
              <img src={art} alt={alt} draggable={false} />
              {exploded && <span className={styles.planeTag}>Base Art</span>}
            </div>
          )}
          {layers?.mg && (
            <div className={`${styles.plane} ${styles.planeMg}`}>
              <img src={layers.mg} alt="" draggable={false} />
              {exploded && <span className={styles.planeTag}>Midground</span>}
            </div>
          )}
          {layers?.frame && (
            <div className={`${styles.plane} ${styles.planeFrame}`}>
              <img src={layers.frame} alt={alt} draggable={false} />
              {exploded && <span className={styles.planeTag}>Vector Frame</span>}
            </div>
          )}
          {(exploded || !layers?.fg) && (
            <div className={`${styles.plane} ${styles.planeFinish}`}>
              <CardTreatmentOverlay finish={finish} layers={layers} inheritLight />
              {exploded && <span className={styles.planeTag}>Surface Finish</span>}
            </div>
          )}
        </div>
        {layers?.fg && (
          <div className={`${styles.plane} ${styles.planeFg}`} style={{ '--popout-bleed': bleedPct } as CSSProperties}>
            <img src={layers.fg} alt="" draggable={false} />
            {!exploded && finish !== 'matte' && (
              <div
                className={styles.fgFinishClip}
                style={{
                  maskImage: `url("${layers.fg}")`,
                  WebkitMaskImage: `url("${layers.fg}")`,
                }}
              >
                <CardTreatmentOverlay finish={finish} layers={layers} inheritLight />
              </div>
            )}
            {exploded && <span className={styles.planeTag}>Foreground Hero</span>}
          </div>
        )}
        {layers?.vfx && (
          <div className={`${styles.plane} ${styles.planeVfx}`}>
            <img src={layers.vfx} alt="" draggable={false} />
            {exploded && <span className={styles.planeTag}>Floating VFX</span>}
          </div>
        )}
        {exploded && (layers?.foilMask || layers?.fx) && (
          <div className={`${styles.plane} ${styles.planeMask}`}>
            <img src={layers.foilMask ?? layers.fx} alt="" draggable={false} />
            <span className={styles.planeTag}>{layers.fx ? 'Depth + Foil Map' : 'Foil Mask'}</span>
          </div>
        )}
      </div>
    );
  }

  return (
    <div className={styles.stage} data-treatment={treatment} data-finish={finish}>
      <div className={styles.clip}>
        <img
          className={styles.fallbackArt}
          src={art}
          alt={alt}
          draggable={false}
        />
        {useWebgl && (
          <canvas
            ref={canvasRef}
            className={[styles.canvas, webglReady ? styles.canvasReady : ''].join(' ')}
            aria-hidden="true"
          />
        )}
        {(!useWebgl || webglFailed) && !locked && <CardTreatmentOverlay finish={finish} layers={layers} />}
      </div>
      {hasPopoutFg && !locked && (
        <img
          className={styles.popoutFg}
          src={layers!.fg}
          alt=""
          draggable={false}
          aria-hidden="true"
          style={{ '--popout-bleed': bleedPct } as CSSProperties}
        />
      )}
      {layers?.vfx && !locked && (
        <img
          className={styles.planeVfx}
          src={layers.vfx}
          alt=""
          draggable={false}
          aria-hidden="true"
        />
      )}
    </div>
  );
}
