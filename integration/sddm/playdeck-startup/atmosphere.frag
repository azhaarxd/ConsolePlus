#version 440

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

float lightBand(float distanceToBand, float width) {
    return exp(-abs(distanceToBand) / width);
}

float noise(vec2 point) {
    return fract(sin(dot(point, vec2(127.1, 311.7))) * 43758.5453);
}

void main() {
    vec2 uv = qt_TexCoord0;
    float time = scene.clock;
    vec2 position = (uv - vec2(0.65, 0.49)) * vec2(scene.aspect, 1.0);
    position.x += scene.consoleMix * 0.12;

    vec3 night = mix(vec3(0.026, 0.044, 0.107), vec3(0.070, 0.083, 0.107), scene.desktopMix);
    vec3 blue = mix(vec3(0.15, 0.34, 0.80), vec3(0.16, 0.34, 0.54), scene.desktopMix);
    vec3 ice = mix(vec3(0.29, 0.66, 0.93), vec3(0.51, 0.66, 0.76), scene.desktopMix);
    vec3 violet = mix(vec3(0.47, 0.26, 0.74), vec3(0.29, 0.31, 0.37), scene.desktopMix);

    float horizon = position.y + 0.34 * position.x
        + 0.19 * sin(position.x * 2.9 + 0.42 * sin(time * 0.19));
    float drift = 0.075 * sin(time * 0.31 + position.x * 2.4);
    float broadLight = exp(-2.25 * length(position * vec2(0.92, 1.08)));
    vec3 result = night + blue * broadLight * 0.42 + violet * broadLight * 0.14;

    float rightLight = smoothstep(-1.02, 0.29, position.x);
    for (int i = 0; i < 5; ++i) {
        float layer = float(i);
        float lowerEdge = horizon - (layer - 2.0) * 0.080 - drift
            + 0.048 * sin(position.x * (2.8 + 0.2 * layer) + layer + 0.22 * time);
        float veil = lightBand(lowerEdge, 0.076 + layer * 0.008);
        float seam = lightBand(lowerEdge, 0.0025 + layer * 0.001);
        vec3 tint = mix(blue, ice, layer * 0.19);
        result += tint * veil * (0.037 + rightLight * 0.085);
        result += mix(violet, ice, layer * 0.18) * seam * rightLight * (0.095 - layer * 0.01);
    }
    float crest = horizon + 0.21 + 0.07 * sin(position.x * 4.0 + time * 0.34);
    float wake = lightBand(crest + drift * 0.6, 0.118);
    result += mix(violet, ice, smoothstep(-0.4, 0.55, position.x)) * wake
        * rightLight * mix(0.16, 0.29, scene.consoleMix);

    vec2 starField = uv * vec2(220.0 * scene.aspect, 220.0);
    vec2 starCell = floor(starField);
    float random = noise(starCell);
    float star = 1.0 - smoothstep(0.06, 0.22, length(fract(starField) - 0.5));
    float flicker = 0.42 + 0.28 * sin(time * (0.6 + random) + random * 61.0);
    result += ice * star * step(0.987, random) * flicker * rightLight;
    result += (noise(floor(uv * 1290.0)) - 0.5) * 0.023;

    float vignette = 1.0 - 0.38 * smoothstep(0.28, 0.76, length(uv - 0.5));
    result *= vignette * mix(1.0, 0.72, scene.desktopMix);
    color = vec4(result, 1.0) * scene.qt_Opacity;
}
