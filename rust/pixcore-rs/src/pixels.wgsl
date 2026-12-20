// Four adjacent bytes share one storage word. Each writer owns a whole word.
@group(0) @binding(0) var<storage,read> src: array<u32>;
@group(0) @binding(1) var<storage,read> other: array<u32>;
@group(0) @binding(2) var<storage,read> mask: array<u32>;
@group(0) @binding(3) var<storage,read_write> dst: array<atomic<u32>>;
@group(0) @binding(4) var<uniform> args: vec4u; // width, pixels, kernel, parameter

fn byte_at(word:u32, i:u32) -> u32 { return (word >> ((i & 3u)*8u)) & 255u; }
fn a(i:u32) -> u32 { return byte_at(src[i/4u],i); }
fn b(i:u32) -> u32 { return byte_at(other[i/4u],i); }
fn alpha(i:u32) -> u32 { return byte_at(mask[i/4u],i); }
fn delta(i:u32) -> u32 { return max(a(i),b(i))-min(a(i),b(i)); }
fn diff(i:u32) -> u32 {
    let c=i*3u;
    return max(delta(c),max(delta(c+1u),delta(c+2u)));
}

fn coverage(i:u32) -> u32 {
    if args.z==16u {return alpha(i);}
    return a(i);
}

fn neighborhood(i:u32) -> u32 {
    let width=args.x;
    let height=args.y/width;
    let radius=args.w;
    let x=i%width;
    let y=i/width;
    let decisive=select(255u,0u,args.z==5u);
    var dist=min(radius,min(min(x+1u,width-x),min(y+1u,height-y)));
    let feather=args.z==8u || args.z==16u;
    if feather && coverage(i)==0u { return 0u; }
    for(var row=max(y,radius)-radius;row<=min(y+radius,height-1u);row++){
        for(var col=max(x,radius)-radius;col<=min(x+radius,width-1u);col++){
            let sample=coverage(row*width+col);
            let dx=max(col,x)-min(col,x);
            let dy=max(row,y)-min(row,y);
            if feather {
                if sample==0u { dist=min(dist,max(dx,dy)); }
            } else if sample==decisive && (args.z!=7u || dx*dx+dy*dy<=radius*radius) {
                return decisive;
            }
        }
    }
    if feather { return (dist*255u+radius/2u)/radius; }
    return 255u-decisive;
}

fn pixel(i:u32) -> u32 {
    switch args.z {
        case 0u: {
            let j=3u*i;
            let lum=(4899u*a(j)+9617u*a(j+1u)+1868u*a(j+2u)+8192u)>>14u;
            return lum ^ args.w;
        }
        case 1u: { return select(0u,255u,diff(i)>args.w); }
        case 3u,16u: {
            var amount=alpha(i/3u);
            if args.z==16u {amount=neighborhood(i/3u);}
            return (b(i)*amount+a(i)*(255u-amount)+127u)/255u;
        }
        case 4u: { return select(a(i),b(i),alpha(i/3u)!=0u); }
        case 11u: { return select(0u,255u,a(i)<=args.w); }
        case 13u: { return select(a(i),b(i%3u),alpha(i/3u)!=0u); }
        case 14u: {
            let channels=args.w & 15u;
            let wide=args.w>>4u;
            let sample=i>>wide;
            let p=sample/channels;
            let channel=sample%channels;
            if alpha(p)==0u || channel>=select(1u,3u,channels>2u) {return a(i);}
            let paint=b(3u*p+channel);
            if wide==1u {
                let lo=2u*sample;
                let value=a(lo)+256u*a(lo+1u);
                if (value+128u)/257u==paint { return a(i); }
            }
            return paint;
        }
        case 9u: {
            let p=i/3u;
            if alpha(p)==0u { return a(i); }
            let x=p%args.x;
            let stride=args.x*3u;
            let left=i-select(3u,0u,x==0u);
            let right=i+select(3u,0u,x+1u==args.x);
            let up=i-select(stride,0u,p<args.x);
            let down=i+select(stride,0u,p+args.x>=args.y);
            return (a(left)+a(right)+a(up)+a(down)+2u)/4u;
        }
        default: { return neighborhood(i); }
    }
}

@compute @workgroup_size(128)
fn pixels(@builtin(global_invocation_id) id:vec3u) {
    let i=id.x+id.y*(32768u*128u);
    if args.z==12u {
        if i<args.y {atomicAdd(&dst[a(i)],1u);}
        return;
    }
    if args.z==15u {
        if i<args.y && alpha(i)!=0u && (a(i*3u)!=a(i*3u+1u) || a(i*3u+1u)!=a(i*3u+2u)) {
            atomicOr(&dst[0],1u);
        }
        return;
    }
    if args.z==10u {
        if i<args.y && alpha(i)==0u {
            for(var k=0u;k<args.w;k++){
                let offset=i*args.w+k;
                if a(offset)!=b(offset) { atomicAdd(&dst[0],1u); break; }
            }
        }
        return;
    }
    if args.z==2u {
        if i<args.y && alpha(i)==0u {
            let d=diff(i);
            if d>args.w { atomicAdd(&dst[0],1u); }
            if d!=0u { atomicMax(&dst[1],d); }
        }
        return;
    }
    var len=select(args.y,3u*args.y,args.z==3u || args.z==4u || args.z==9u || args.z==13u || args.z==16u);
    if args.z==14u {len=args.y*(args.w & 15u)*(1u+(args.w>>4u));}
    if 4u*i>=len {return;}
    var word=0u;
    for(var lane=0u;lane<4u && i*4u+lane<len;lane++){
        word |= pixel(i*4u+lane) << (lane*8u);
    }
    atomicStore(&dst[i],word);
}
