// Common bindings for the three passes of the built-in ASCII wallpaper.
// Coordinates are top-down in Direct3D. Color is written at cell resolution
// until the final pass prints the glyphs into the swap chain.
cbuffer Frame : register(b0) {
    float2 grid; float t, aspect;
    float phase, dt, particles, blood;
    float glow, fog, light, motion;
    float density; int state, neutral; float padding;
};
Texture2D noiseMap : register(t0);
Texture2D actor : register(t1);
Texture2D water : register(t2);
Texture2D letters : register(t3);
Texture2D scene : register(t4);
SamplerState linearClamp : register(s0);
SamplerState linearWrap : register(s1);
#define mix lerp
#define fract frac
#define mod fmod
#define texture(tex,pt) tex.Sample(linearClamp,pt)
#define textureLod(tex,pt,lod) tex.SampleLevel(linearClamp,pt,lod)
#define texelFetch(tex,pt,lod) tex.Load(int3(pt,lod))

void vertex(uint id : SV_VertexID, out float4 clip : SV_Position, out float2 uv : TEXCOORD0) {
    uv = float2((id<<1)&2,id&2);
    clip = float4(uv.x*2-1,1-uv.y*2,0,1);
}
