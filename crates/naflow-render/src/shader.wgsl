// Ubershader Naflow : une instance = une primitive (rectangle, ombre, glyphe, image).
// Toute l'interface est dessinée en UN appel instancié, dans l'ordre du peintre.
// Antialiasing analytique par champs de distance (SDF) : pas de MSAA nécessaire.

struct Globals {
    viewport: vec2<f32>,
    _pad: vec2<f32>,
};

@group(0) @binding(0) var<uniform> globals: Globals;
@group(0) @binding(1) var mask_tex: texture_2d<f32>;
@group(0) @binding(2) var color_tex: texture_2d<f32>;
@group(0) @binding(3) var samp: sampler;

struct Instance {
    @location(0) rect: vec4<f32>,         // zone couverte (px)
    @location(1) color: vec4<f32>,        // couleur sRGB non prémultipliée
    @location(2) border_color: vec4<f32>,
    @location(3) radii: vec4<f32>,        // hg, hd, bd, bg
    @location(4) shape: vec4<f32>,        // forme (x,y,l,h) ou uv (u0,v0,u1,v1)
    @location(5) clip: vec4<f32>,         // rectangle de découpe (x,y,l,h)
    @location(6) params: vec4<f32>,       // genre, bordure, flou, rayon de découpe
};

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) p: vec2<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) @interpolate(flat) color: vec4<f32>,
    @location(3) @interpolate(flat) border_color: vec4<f32>,
    @location(4) @interpolate(flat) radii: vec4<f32>,
    @location(5) @interpolate(flat) shape: vec4<f32>,
    @location(6) @interpolate(flat) clip: vec4<f32>,
    @location(7) @interpolate(flat) params: vec4<f32>,
    @location(8) @interpolate(flat) rect: vec4<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vi: u32, inst: Instance) -> VsOut {
    let corner = vec2<f32>(f32(vi & 1u), f32(vi >> 1u));
    let p = inst.rect.xy + corner * inst.rect.zw;
    let ndc = vec2<f32>(p.x / globals.viewport.x * 2.0 - 1.0, 1.0 - p.y / globals.viewport.y * 2.0);
    var out: VsOut;
    out.pos = vec4<f32>(ndc, 0.0, 1.0);
    out.p = p;
    out.uv = mix(inst.shape.xy, inst.shape.zw, corner);
    out.color = inst.color;
    out.border_color = inst.border_color;
    out.radii = inst.radii;
    out.shape = inst.shape;
    out.clip = inst.clip;
    out.params = inst.params;
    out.rect = inst.rect;
    return out;
}

// Distance signée à un rectangle aux coins arrondis (rayons par coin).
fn sd_rounded_box(p: vec2<f32>, center: vec2<f32>, half: vec2<f32>, radii: vec4<f32>) -> f32 {
    let d = p - center;
    var r: f32;
    if (d.x < 0.0) {
        r = select(radii.w, radii.x, d.y < 0.0);
    } else {
        r = select(radii.z, radii.y, d.y < 0.0);
    }
    r = min(r, min(half.x, half.y));
    let q = abs(d) - half + vec2<f32>(r, r);
    return min(max(q.x, q.y), 0.0) + length(max(q, vec2<f32>(0.0, 0.0))) - r;
}

const PI: f32 = 3.141592653589793;

fn gaussian(x: f32, sigma: f32) -> f32 {
    return exp(-(x * x) / (2.0 * sigma * sigma)) / (sqrt(2.0 * PI) * sigma);
}

fn erf2(x: vec2<f32>) -> vec2<f32> {
    let s = sign(x);
    let a = abs(x);
    var r = 1.0 + (0.278393 + (0.230389 + 0.078108 * (a * a)) * a) * a;
    r = r * r;
    return s - s / (r * r);
}

// Ombre d'un rectangle arrondi floutée par une gaussienne (méthode d'Evan Wallace) :
// intégrale analytique en x, 4 échantillons en y. Aucun rendu hors écran.
fn shadow_x(x: f32, y: f32, sigma: f32, corner: f32, half: vec2<f32>) -> f32 {
    let delta = min(half.y - corner - abs(y), 0.0);
    let curved = half.x - corner + sqrt(max(0.0, corner * corner - delta * delta));
    let integral = 0.5 + 0.5 * erf2((x + vec2<f32>(-curved, curved)) * (sqrt(0.5) / sigma));
    return integral.y - integral.x;
}

fn rounded_box_shadow(lower: vec2<f32>, upper: vec2<f32>, point: vec2<f32>, sigma: f32, corner: f32) -> f32 {
    let center = (lower + upper) * 0.5;
    let half = (upper - lower) * 0.5;
    let p = point - center;
    let low = p.y - half.y;
    let high = p.y + half.y;
    let start = clamp(-3.0 * sigma, low, high);
    let end = clamp(3.0 * sigma, low, high);
    let step = (end - start) / 4.0;
    var y = start + step * 0.5;
    var value = 0.0;
    for (var i = 0; i < 4; i = i + 1) {
        value = value + shadow_x(p.x, p.y - y, sigma, corner, half) * gaussian(y, sigma) * step;
        y = y + step;
    }
    return value;
}

fn premul(c: vec4<f32>) -> vec4<f32> {
    return vec4<f32>(c.rgb * c.a, c.a);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let kind = i32(in.params.x + 0.5);

    // Découpe (clip) arrondie, antialiasée.
    let clip_half = in.clip.zw * 0.5;
    let clip_d = sd_rounded_box(in.p, in.clip.xy + clip_half, clip_half, vec4<f32>(in.params.w));
    let clip_cov = clamp(0.5 - clip_d, 0.0, 1.0);
    if (clip_cov <= 0.0) {
        discard;
    }

    var out = vec4<f32>(0.0);
    if (kind == 0) {
        // Rectangle arrondi + bordure.
        let half = in.shape.zw * 0.5;
        let center = in.shape.xy + half;
        let d = sd_rounded_box(in.p, center, half, in.radii);
        let cov = clamp(0.5 - d, 0.0, 1.0);
        let bw = in.params.y;
        var c = premul(in.color);
        if (bw > 0.0) {
            let inner_half = max(half - vec2<f32>(bw), vec2<f32>(0.0));
            let inner_radii = max(in.radii - vec4<f32>(bw), vec4<f32>(0.0));
            let di = sd_rounded_box(in.p, center, inner_half, inner_radii);
            let inner = clamp(0.5 - di, 0.0, 1.0);
            c = mix(premul(in.border_color), c, inner);
        }
        out = c * cov;
    } else if (kind == 1) {
        // Ombre portée.
        let sigma = max(in.params.z * 0.5, 0.5);
        let lower = in.shape.xy;
        let upper = in.shape.xy + in.shape.zw;
        let corner = min(in.radii.x, min(in.shape.z, in.shape.w) * 0.5);
        let a = rounded_box_shadow(lower, upper, in.p, sigma, corner);
        out = premul(in.color) * a;
    } else if (kind == 2) {
        // Glyphe monochrome (masque de couverture).
        let a = textureSampleLevel(mask_tex, samp, in.uv, 0.0).r;
        out = premul(in.color) * a;
    } else if (kind == 3) {
        // Glyphe en couleur (emoji).
        let t = textureSampleLevel(color_tex, samp, in.uv, 0.0);
        out = premul(t) * in.color.a;
    } else {
        // Image, avec coins arrondis.
        let t = textureSampleLevel(color_tex, samp, in.uv, 0.0);
        let half = in.rect.zw * 0.5;
        let d = sd_rounded_box(in.p, in.rect.xy + half, half, in.radii);
        let cov = clamp(0.5 - d, 0.0, 1.0);
        out = premul(t) * in.color.a * cov;
    }
    return out * clip_cov;
}
