#import bevy_pbr::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
}
@group(#{MATERIAL_BIND_GROUP}) @binding(100) var<uniform> sun: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(101) var<uniform> gaze: vec4<f32>;

// Stagger overlapping dabs along the plane of a static surface.
fn pigment(p: vec3<f32>) -> f32 {
    var v = fract(p * vec3<f32>(0.1031,0.11369,0.13787));
    v += dot(v,v.yzx + 19.19);
    return fract((v.x+v.y)*v.z);
}
fn wash(p: vec3<f32>) -> f32 {
    let i=floor(p);
    let t=smoothstep(vec3<f32>(0.11),vec3<f32>(0.89),fract(p));
    let x=vec3<f32>(1.,0.,0.);
    let y=x.zxy;
    let z=x.yzx;
    return mix(mix(mix(pigment(i),pigment(i+x),t.x),mix(pigment(i+y),pigment(i+y+x),t.x),t.y),
        mix(mix(pigment(i+z),pigment(i+z+x),t.x),mix(pigment(i+y+z),pigment(i+y+x+z),t.x),t.y),t.z)-0.5;
}
// Red light travels farther across the terminator than green or blue.
fn skin_scatter(albedo: vec3<f32>, nl: f32) -> vec3<f32> {
    let band=smoothstep(-.55,.03,nl)*(1.-smoothstep(.03,.52,nl));
    return albedo*vec3<f32>(.074,.039,.024)*band;
}
@fragment
fn fragment(v:VertexOutput,@builtin(front_facing) front:bool)->FragmentOutput {
    var surface=v;
#ifdef VERTEX_UVS_A
    if sun.w > 3.5 && sun.w < 4.5 {
        let center=vec2<f32>(.514,.455);
        surface.uv=center+.905*(v.uv-center);
    }
    // Invert the head's cylindrical atlas only inside the eye openings.
    // Keep the lashes and the skin at the canthi fixed as the iris travels.
    if sun.w > 2.5 && sun.w < 3.5 && v.uv.y < 0.5 {
        let x=104.*sin((v.uv.x-0.5)*6.2831853);
        let y=v.uv.y*626.+166.;
        let eye=(abs(x)-49.)/24.;
        let h=y-320.+2.6*eye;
        let mask=(1.-smoothstep(0.52,0.98,eye*eye+h*h/78.))*step(abs(v.uv.x-0.5),0.2);
        surface.uv=v.uv-gaze.xy*vec2<f32>(0.00173,0.00160)*mask*(1.-gaze.z);
    }
#endif
    var s=pbr_input_from_standard_material(surface,front);
    s.material.base_color=alpha_discard(s.material,s.material.base_color);
    let p=v.world_position.xyz;
    // Actor materials do not inherit stationary pigment, window or lamp coordinates.
    if sun.w > 1.5 {
        let base=s.material.base_color.rgb;
        let skin=smoothstep(0.035,0.19,base.r-base.b)*smoothstep(0.055,0.28,base.g);
        let facing=dot(s.N,sun.xyz);
        let fill=mix(vec3<f32>(0.14,0.13,0.145),vec3<f32>(0.22,0.17,0.16),skin);
        let wrap=1.-smoothstep(-0.16,0.45,facing);
        let edge=pow(1.-clamp(dot(s.N,s.V),0.,1.),3.);
        let rim=edge*smoothstep(-0.35,0.6,facing);
        let litActor=apply_pbr_lighting(s);
        let bounce=base*fill*(0.48+wrap)+skin*wrap*vec3<f32>(0.041,0.009,0.006);
        // The painted atlas already contains the planes of the face. Retain
        // that value structure while lifting occluded eye sockets.
        let late=1.-smoothstep(0.27,0.63,sun.y);
        let key=mix(vec3<f32>(1.0,0.965,0.935),vec3<f32>(0.89,0.59,0.43),late);
        let diffuse=base*key*(0.66+0.33*smoothstep(-0.52,0.86,facing));
        var rgb=litActor.rgb*0.33+diffuse+bounce*0.43+rim*vec3<f32>(0.088,0.066,0.043);
        if sun.w > 3.5 && sun.w < 4.5 {
            // Corneal reflection of the broad key and a smaller window.
            let iris=1.-smoothstep(.12,.42,base.g);
            rgb=rgb*mix(vec3<f32>(.76,.71,.63),vec3<f32>(1.44,1.56,1.26),iris);
            let half_vector=normalize(s.V+normalize(vec3<f32>(-0.42,0.52,1.0)));
            let gloss=max(dot(s.N,half_vector),0.);
            rgb+=vec3<f32>(1.,0.94,0.83)*(.85*pow(gloss,620.)+0.10*pow(gloss,32.));
        }
        if sun.w > 4.5 && sun.w < 5.5 {
            let h=s.V+sun.xyz;
            let halfDir=h*inverseSqrt(max(dot(h,h),1e-6));
            let nh=clamp(dot(s.N,halfDir),0.,1.);
            if base.r>.55 && base.r>base.b*2.5 && base.g>.20 {
                // Amber enamel shares the hair node but has no fibres.
                rgb=base*key*(.98+.32*facing)+litActor.rgb*.12+
                    vec3<f32>(.48,.34,.16)*pow(nh,32.);
            } else {
                // Older exports lack tangents. Project gravity onto the lock.
                var strand=vec3<f32>(0.,-1.,0.)+s.N*s.N.y;
#ifdef VERTEX_TANGENTS
                strand=v.world_tangent.xyz;
#endif
                strand*=inverseSqrt(max(dot(strand,strand),1e-5));
                // Shift the two longitudinal lobes along the combed ribbon.
                let sh=dot(strand,halfDir);
                let secondary=(sh-.11)/.25;
                let primary=(sh+.05)/.115;
                let wrapped=clamp(.40+.60*facing,0.,1.);
                let visibility=smoothstep(-.32,.46,facing)*nh;
                let silk=exp(-secondary*secondary)*visibility;
                let crest=exp(-primary*primary)*visibility;
                let through=edge*smoothstep(.05,.82,-dot(s.V,sun.xyz));
                let tint=base*(.71+.56*wrapped+.52*silk);
                rgb=key*(tint+vec3<f32>(.042,.032,.024)*crest+
                    vec3<f32>(.055,.026,.014)*through)+litActor.rgb*.08+
                    vec3<f32>(.012,.008,.006)*(.8+rim);
            }
        }
        if sun.w > 5.5 && sun.w < 6.5 {
            // Layer short, crossing strokes over the warm planes of the face.
            let q=vec3<f32>(p.x+p.y*.83,p.y-p.x*.61,p.z);
            let broad=wash(q*vec3<f32>(56.,142.,85.));
            let dry=wash(q*vec3<f32>(150.,530.,280.)+broad*.78);
            let fleck=wash(vec3<f32>(q.y,q.x,q.z)*vec3<f32>(75.,256.,140.));
            let value=1.+.066*broad+.074*dry+.048*fleck;
            let plane=smoothstep(-.28,.71,facing+.14*broad);
            let warm=vec3<f32>(1.05,1.04,1.005);
            let cool=vec3<f32>(.96,.93,.96);
            rgb=(base*key*mix(cool,warm,plane)*(.83+.29*plane)
                +litActor.rgb*.23+bounce*.38+skin_scatter(base,facing))*value;
        }
        if sun.w > 6.5 {
            // Studio portrait. Broad softbox, cool return and a warm edge.
            let lightDir=normalize(vec3<f32>(-.48,.68,.72));
            let soft=clamp(.58*dot(s.N,lightDir)+.55,0.,1.);
            let broad=pow(max(dot(s.N,normalize(lightDir+s.V)),0.),38.);
            let velvet=vec3<f32>(.76,.78,.87)+vec3<f32>(.48,.47,.44)*soft;
            let shade=base*velvet*mix(vec3<f32>(1.),key,.67);
            rgb=shade*.95+litActor.rgb*.18+vec3<f32>(.066,.057,.054)*broad+
                edge*vec3<f32>(.04,.035,.03)+skin_scatter(base,dot(s.N,lightDir));
        }
        var actor:FragmentOutput;
        actor.color=main_pass_post_lighting_processing(s,vec4<f32>(rgb,litActor.a));
        return actor;
    }
    let tooth=vec3<f32>(p.x+0.25*p.z,p.y+0.19*p.x-0.11*p.z,p.z-0.27*p.x);
    let footprint=max(length(dpdx(p)),length(dpdy(p)));
    let strokes=wash(tooth*vec3<f32>(7.,32.,9.))*(1.-smoothstep(0.012,0.045,footprint));
    let grain=wash(tooth*vec3<f32>(32.,160.,44.))*(1.-smoothstep(0.002,0.009,footprint));
    let broken=wash(tooth*vec3<f32>(3.5,9.,4.)+strokes*0.21);
    let tint=wash(p*2.8)*0.75+broken+strokes*0.86+grain*0.42;
    let albedo=s.material.base_color.rgb;
    let grey=dot(albedo,vec3<f32>(0.2126,0.7152,0.0722));
    let paint=max(vec3<f32>(0.),mix(vec3<f32>(grey),albedo,1.16))*(1.+tint*vec3<f32>(0.34,0.30,0.23));
    s.material.base_color=vec4<f32>(paint,s.material.base_color.a);
    s.material.perceptual_roughness=max(s.material.perceptual_roughness,0.64);
    let lit=apply_pbr_lighting(s);
    let value=dot(lit.rgb,vec3<f32>(0.2126,0.7152,0.0722))/max(grey,0.04);
    let light=smoothstep(0.09,0.48,value+0.06*strokes);
    let plane=smoothstep(-0.14,0.42,dot(s.N,sun.xyz)+0.09*tint);
    let shadow=vec3<f32>(0.71,0.88,1.24);
    let warm=vec3<f32>(1.10,1.03,0.94);
    // Cool sky fill and light bounced from the limestone square.
    let sky=vec3<f32>(0.18,0.22,0.32);
    let bounce=vec3<f32>(0.25,0.17,0.12);
    let fill=mix(bounce,sky,smoothstep(-0.7,0.6,s.N.y));
    let foliage=smoothstep(0.0,0.032,paint.g-max(paint.r,paint.b));
    let rim=foliage*max(0.,dot(-s.N,sun.xyz))*vec3<f32>(0.33,0.37,0.11);
    var color=lit.rgb*mix(shadow,warm,light*plane)*0.82+paint*(fill*(1.-light)+rim);
    // Local contact shading for the fixed courtyard set.
    if p.y < 0.09 && p.z > 2.3 {
        let pots=array<vec3<f32>,5>(
            vec3<f32>(-1.59,2.88,0.24), vec3<f32>(-1.13,3.16,0.13),
            vec3<f32>(1.28,2.85,0.19), vec3<f32>(2.42,2.94,0.27),
            vec3<f32>(2.04,3.24,0.14));
        var visibility=1.;
        for(var i=0;i<5;i++) {
            let pot=pots[i];
            visibility*=0.37+0.63*smoothstep(pot.z*0.45,pot.z*1.8,distance(p.xz,pot.xy));
        }
        let stepEdge=length(max(abs(p.xz-vec2<f32>(0.,2.69))-vec2<f32>(0.93,0.52),vec2<f32>(0.)));
        visibility*=0.56+0.44*smoothstep(0.,0.17,stepEdge);
        color*=visibility;
    }
    if abs(p.z-2.35)<0.02 && abs(p.x)<3.15 {
        let lintel=length(max(abs(vec2<f32>(abs(p.x)-1.48,p.y-3.39))-vec2<f32>(0.74,0.12),vec2<f32>(0.)));
        color*=0.53+0.47*smoothstep(0.,0.24,lintel);
        color*=0.67+0.33*smoothstep(0.32,1.12,p.y);
    }
    // The static study reserves the backdrop plane and a cool glass colour for sky and glass.
    let late=1.-smoothstep(0.27,0.63,sun.y);
    let lamp=distance(p,vec3<f32>(-1.05,2.45,2.82));
    color+=paint*vec3<f32>(1.55,0.55,0.12)*late/(1.+lamp*lamp*8.);
    let glass=distance(albedo,vec3<f32>(24.,49.,74.)/255.)<0.002;
    if p.z < -39.8 || glass {
        let direction=normalize(-s.V);
        let h=smoothstep(-0.04,0.79,direction.y);
        let q=vec3<f32>(direction.x, direction.y, direction.z);
        let cloud=wash(q*vec3<f32>(5.,12.,4.))+0.6*wash(q*vec3<f32>(13.,31.,11.))+0.22*wash(q*vec3<f32>(34.,64.,18.));
        let clear=mix(vec3<f32>(0.93,1.34,1.86),vec3<f32>(0.058,0.28,0.75),h);
        let sunset=mix(vec3<f32>(2.2,0.77,0.3),vec3<f32>(0.18,0.21,0.47),h);
        color=mix(mix(clear,sunset,late),mix(vec3<f32>(1.8,1.84,1.93),vec3<f32>(1.68,0.66,0.48),late),0.68*smoothstep(0.19,0.67,cloud));
        if glass {
            let reflectivity=0.065+0.08*smoothstep(3.5,5.0,p.y);
            let curtain=0.7+0.3*sin(p.x*22.+0.9*sin(p.y*2.));
            let interior=vec3<f32>(1.85,0.70,0.175)*curtain;
            let glassRay=reflect(direction,s.N);
            let horizon=smoothstep(-0.12,0.38,glassRay.y+0.09*wash(glassRay*11.));
            let reflection=mix(vec3<f32>(0.025,0.038,0.013),clear*reflectivity,horizon);
            let drape=smoothstep(0.15,0.49,abs(abs(p.x)-1.48)+0.05*sin(p.y*3.));
            let fabric=vec3<f32>(0.105,0.085,0.058)*curtain*drape;
            let room=vec3<f32>(0.014,0.019,0.022)+fabric+reflection*0.55;
            let glow=interior*(0.52+0.48*drape)*(0.88+0.12*sin(4.*p.y));
            color=mix(room,glow,late);
        }
    }
    var out:FragmentOutput;
    out.color=main_pass_post_lighting_processing(s,vec4<f32>(color,lit.a));
    return out;
}
