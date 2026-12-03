#version 440

// The Console+ startup background, matching src/lib/graphics/bootWave.ts and
// SystemBackdrop.svelte (cobalt palette): a radial navy glow, two bundles of flowing
// light ribbons with a travelling highlight, twinkling motes and a vignette. Signing in
// therefore leads straight into the same background as the intro and wake screen.
// Rebuild after editing:
//   /usr/lib/qt6/bin/qsb --glsl "100 es,120,150" -o atmosphere.frag.qsb atmosphere.frag

layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 color;

layout(std140, binding = 0) uniform Scene {
    mat4 qt_Matrix;
    float qt_Opacity;
    float clock;
    float aspect;
    float consoleMix;
    float desktopMix;
} scene;

const float TAU = 6.28318530718;

float hash(float i, float k) {
    return fract(sin((i + 1.0) * 12.9898 + k * 78.233) * 43758.5453);
}

// Height of one line of a ribbon at horizontal position u (both as fractions of the screen).
float ribbonY(vec4 shape, vec2 motion, float u, float t, float lane) {
    float y0 = shape.x;
    float amp = shape.y;
    float twist = shape.z;
    float speed = motion.x;
    float phase = motion.y;
    float centre = y0 + amp * (sin(u * TAU * 0.9 + t * speed + phase)
        + 0.45 * sin(u * TAU * 1.7 - t * speed * 1.3 + phase * 1.7));
    float fan = twist * sin(u * TAU * 1.15 + t * speed * 0.8 + phase * 0.6);
    return centre + fan * (lane - 0.5) * 2.0 + 0.0035 * sin(u * TAU * 3.0 + lane * 9.0 + t * 0.6);
}

// Brightness of the lines across the screen: none at the edges, strongest in the middle.
float edgeFade(float u) {
    if (u < 0.18) return mix(0.0, 0.55, u / 0.18);
    if (u < 0.5) return mix(0.55, 0.8, (u - 0.18) / 0.32);
    if (u < 0.82) return mix(0.8, 0.55, (u - 0.5) / 0.32);
    return mix(0.55, 0.0, clamp((u - 0.82) / 0.18, 0.0, 1.0));
}

vec3 ribbon(vec2 uv, float t, float px, vec4 shape, vec2 motion, float lines, vec3 tint, vec3 highlight) {
    float alpha = shape.w;
    float u = uv.x;
    float strength = alpha / 0.2;

    // Soft glow around the centre line.
    float d = abs(uv.y - ribbonY(shape, motion, u, t, 0.5));
    vec3 result = tint * strength * (0.02 * smoothstep(0.06, 0.0, d)
        + 0.035 * smoothstep(0.0275, 0.0, d)
        + 0.06 * smoothstep(0.01, 0.0, d));

    float sweep = mod(t * 0.2 + motion.y * 0.13, 1.5) - 0.25;
    float shine = max(0.0, 1.0 - abs(u - sweep) / 0.14);
    vec3 lineColour = tint * alpha * edgeFade(u) + highlight * alpha * 1.4 * shine;
    for (int k = 0; k < 26; ++k) {
        if (float(k) >= lines) break;
        float lane = float(k) / (lines - 1.0);
        float y = ribbonY(shape, motion, u, t, lane);
        result += lineColour * smoothstep(px * 1.2, 0.0, abs(uv.y - y));
    }
    return result;
}

vec3 radialBase(vec2 uv) {
    vec3 c0 = vec3(0.039, 0.102, 0.251); // #0a1a40
    vec3 c1 = vec3(0.027, 0.071, 0.196); // #071232
    vec3 c2 = vec3(0.016, 0.039, 0.114); // #040a1d
    vec3 c3 = vec3(0.008, 0.020, 0.055); // #02050e
    float r = length(vec2((uv.x - 0.5) / 1.3, (uv.y - 0.64) / 0.95));
    if (r < 0.22) return mix(c0, c1, r / 0.22);
    if (r < 0.45) return mix(c1, c2, (r - 0.22) / 0.23);
    if (r < 0.70) return mix(c2, c3, (r - 0.45) / 0.25);
    return mix(c3, vec3(0.0), clamp((r - 0.70) / 0.30, 0.0, 1.0));
}

void main() {
    vec2 uv = qt_TexCoord0;
    float t = scene.clock + 6.0;
    float px = max(fwidth(uv.y), 0.0004);

    vec3 front = vec3(150.0, 190.0, 255.0) / 255.0;
    vec3 back = vec3(118.0, 148.0, 255.0) / 255.0;
    vec3 highlight = vec3(235.0, 244.0, 255.0) / 255.0;
    vec3 steel = vec3(0.51, 0.62, 0.72);
    front = mix(front, steel, scene.desktopMix * 0.8);
    back = mix(back, steel * 0.85, scene.desktopMix * 0.8);

    vec3 result = radialBase(uv);
    result = mix(result, vec3(dot(result, vec3(0.3, 0.5, 0.2))) * vec3(0.9, 1.0, 1.15), scene.desktopMix * 0.7);

    float lift = mix(0.85, 1.0, scene.consoleMix);
    vec4 frontShape = vec4(0.6, 0.07, 0.05, 0.3);
    vec2 frontMotion = vec2(0.34, 0.0);
    result += lift * ribbon(uv, t, px, frontShape, frontMotion, 26.0, front, highlight);
    result += lift * ribbon(uv, t, px, vec4(0.65, 0.05, 0.034, 0.15), vec2(-0.24, 2.1), 14.0, back, highlight);

    // Motes twinkling along the front ribbon.
    for (int i = 0; i < 38; ++i) {
        float fi = float(i);
        float mu = fract(hash(fi, 1.0) + t * (0.004 + hash(fi, 3.0) * 0.012));
        vec2 centre = vec2(mu, ribbonY(frontShape, frontMotion, mu, t, 0.5) + (hash(fi, 2.0) - 0.5) * 0.16);
        float radius = (0.6 + hash(fi, 4.0) * 1.6) * 3.0 * px;
        float twinkle = pow(0.5 + 0.5 * sin(t * (0.6 + hash(fi, 5.0) * 1.4) + hash(fi, 6.0) * TAU), 3.0);
        float a = twinkle * sin(3.14159265 * mu) * 0.85;
        vec2 offset = (uv - centre) * vec2(scene.aspect, 1.0);
        float glow = 1.0 - clamp(length(offset) / radius, 0.0, 1.0);
        result += mix(vec3(0.67, 0.78, 1.0), vec3(0.92, 0.95, 1.0), glow) * a * glow * glow;
    }

    float edge = length(vec2((uv.x - 0.5) / 0.85, (uv.y - 0.5) / 0.80));
    result *= 1.0 - 0.75 * clamp((edge - 0.55) / 0.45, 0.0, 1.0);
    color = vec4(result, 1.0) * scene.qt_Opacity;
}
