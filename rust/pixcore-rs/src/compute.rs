//! Hardware acceleration is optional. Callers retain the validated CPU implementation.
use std::{
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::Duration,
};
use wgpu::{self as w, util::DeviceExt};

static DEVICE: OnceLock<Result<Gpu, &'static str>> = OnceLock::new();
static FAILED: AtomicBool = AtomicBool::new(false);

pub fn cpu_only() {
    let _ = DEVICE.set(Err("CPU-only requested"));
}

fn device() -> Result<&'static Gpu, &'static str> {
    let gpu = DEVICE
        .get_or_init(|| {
            if std::env::var_os("REVAYAT_DEVICE").is_some_and(|v| v != "auto") {
                return Err("CPU-only requested");
            }
            std::panic::catch_unwind(Gpu::new).unwrap_or(Err("GPU initialization failed"))
        })
        .as_ref()
        .map_err(|e| *e)?;
    if FAILED.load(Ordering::Relaxed) {
        return Err("GPU error or timeout");
    }
    Ok(gpu)
}

pub fn status() -> serde_json::Value {
    match device() {
        Ok(gpu) => serde_json::json!({"backend":gpu.backend,"adapter":gpu.name}),
        Err(reason) => serde_json::json!({"backend":"cpu","reason":reason}),
    }
}

#[derive(Clone, Copy, PartialEq)]
#[repr(u32)]
pub enum Kernel {
    Gray = 0,
    Changed,
    Outside,
    Blend,
    Replace,
    Erode,
    Dilate,
    Disc,
    Feather,
    Diffuse,
    OutsideSamples,
    Threshold,
    Histogram,
    Fill,
    Native,
    Promote,
    FeatherBlend,
}

/// The transfer budget bounds scratch memory even with concurrent page workers.
pub fn run(
    kernel: Kernel,
    width: usize,
    a: &[u8],
    b: &[u8],
    mask: &[u8],
    param: usize,
) -> Option<Vec<u8>> {
    use Kernel::*;
    let morphology = matches!(kernel, Erode | Dilate | Disc | Feather);
    let mono = morphology || matches!(kernel, Threshold | Histogram);
    let count = if matches!(kernel, OutsideSamples | Native) {
        mask.len()
    } else if mono {
        a.len()
    } else {
        a.len() / 3
    };
    if !(65_536..=16_777_216).contains(&count)
        || width == 0
        || !count.is_multiple_of(width)
        || (!mono && !matches!(kernel, OutsideSamples | Native) && a.len() != 3 * count)
        || (kernel == Native
            && (!matches!(param,1..=4|17..=20)
                || a.len() != count * (param & 15) * (1 + (param >> 4))
                || b.len() != count * 3))
        || (kernel == Fill && b.len() != 3)
        || (kernel == OutsideSamples
            && (!(1..=8).contains(&param) || a.len() != count * param || a.len() != b.len()))
        || [a, b, mask].iter().any(|v| v.len() > 64 * 1024 * 1024)
        || (matches!(kernel, Changed | Outside | Blend | Replace | FeatherBlend)
            && b.len() != a.len())
        || (matches!(
            kernel,
            Outside | Blend | Replace | Diffuse | Fill | Promote | FeatherBlend
        ) && mask.len() != count)
        || ((morphology || kernel == FeatherBlend) && !(1..=8).contains(&param))
        || (kernel == Diffuse && !(1..=64).contains(&param))
        || param > 255
    {
        return None;
    }
    let gpu = device().ok()?;
    let _lock = gpu.lock.lock().ok()?;
    if FAILED.load(Ordering::Relaxed) {
        return None;
    }
    let n = match kernel {
        Outside | OutsideSamples | Promote => 8,
        Histogram => 256 * 4,
        Blend | Replace | Diffuse | Fill | Native | FeatherBlend => a.len(),
        _ => count,
    };
    let args = [width as u32, count as u32, kernel as u32, param as u32];
    let items = if matches!(kernel, Outside | OutsideSamples | Histogram | Promote) {
        args[1]
    } else {
        n.div_ceil(4) as u32
    };
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        gpu.execute(args, a, b, mask, n, items)
    }))
    .ok()
    .flatten();
    if result.is_none() {
        FAILED.store(true, Ordering::Relaxed);
    }
    result.filter(|_| !FAILED.load(Ordering::Relaxed))
}

const WORKGROUP_SIZE: u32 = 128;
const GROUPS_PER_ROW: u32 = 32_768;

fn dispatch_shape(items: u32) -> [u32; 2] {
    let groups = items.div_ceil(WORKGROUP_SIZE);
    [groups.min(GROUPS_PER_ROW), groups.div_ceil(GROUPS_PER_ROW)]
}

struct Gpu {
    device: w::Device,
    queue: w::Queue,
    pipeline: w::ComputePipeline,
    name: String,
    backend: String,
    lock: Mutex<()>,
}

impl Gpu {
    fn new() -> Result<Self, &'static str> {
        #[cfg(target_os = "linux")]
        if !["/dev/dri", "/dev/nvidiactl", "/dev/dxg"]
            .iter()
            .any(|p| std::path::Path::new(p).exists())
        {
            return Err("no GPU device exposed");
        }
        let instance = w::Instance::default();
        let adapter = pollster::block_on(instance.request_adapter(&w::RequestAdapterOptions {
            power_preference: w::PowerPreference::HighPerformance,
            ..Default::default()
        }))
        .map_err(|_| "no compatible GPU")?;
        let info = adapter.get_info();
        if !matches!(
            info.device_type,
            w::DeviceType::DiscreteGpu | w::DeviceType::IntegratedGpu | w::DeviceType::VirtualGpu
        ) {
            return Err("no hardware adapter");
        }
        let (device, queue) = pollster::block_on(adapter.request_device(&Default::default()))
            .map_err(|_| "GPU device unavailable")?;
        device.on_uncaptured_error(Arc::new(|_: w::Error| {
            FAILED.store(true, Ordering::Relaxed)
        }));
        device.set_device_lost_callback(|_, _| FAILED.store(true, Ordering::Relaxed));
        let scope = device.push_error_scope(w::ErrorFilter::Validation);
        let module = device.create_shader_module(w::include_wgsl!("pixels.wgsl"));
        let pipeline = device.create_compute_pipeline(&w::ComputePipelineDescriptor {
            label: Some("Revayat pixels"),
            layout: None,
            module: &module,
            entry_point: Some("pixels"),
            compilation_options: Default::default(),
            cache: None,
        });
        if let Some(error) = pollster::block_on(scope.pop()) {
            #[cfg(debug_assertions)]
            eprintln!("{error}");
            let _ = error;
            return Err("GPU shader rejected");
        }
        Ok(Self {
            device,
            queue,
            pipeline,
            name: info.name,
            backend: format!("{:?}", info.backend),
            lock: Mutex::new(()),
        })
    }

    fn execute(
        &self,
        args: [u32; 4],
        a: &[u8],
        b: &[u8],
        mask: &[u8],
        n: usize,
        items: u32,
    ) -> Option<Vec<u8>> {
        use w::BufferUsages as U;
        let new = |contents: &[u8], usage| {
            self.device
                .create_buffer_init(&w::util::BufferInitDescriptor {
                    label: None,
                    contents: if contents.is_empty() {
                        &[0; 4]
                    } else {
                        contents
                    },
                    usage,
                })
        };
        let size = n.next_multiple_of(4) as u64;
        let scratch = |usage| {
            self.device.create_buffer(&w::BufferDescriptor {
                label: None,
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        let data = U::STORAGE | U::COPY_SRC;
        let input = new(a, data);
        let other = new(b, U::STORAGE);
        let mask = new(mask, U::STORAGE);
        let output = scratch(data);
        let read = scratch(U::COPY_DST | U::MAP_READ);
        let params = new(&args.map(u32::to_le_bytes).concat(), U::UNIFORM);
        let layout = self.pipeline.get_bind_group_layout(0);
        let group = |src: &w::Buffer, dst: &w::Buffer| {
            let entries = [src, &other, &mask, dst, &params]
                .into_iter()
                .enumerate()
                .map(|(binding, buffer)| w::BindGroupEntry {
                    binding: binding as u32,
                    resource: buffer.as_entire_binding(),
                })
                .collect::<Vec<_>>();
            self.device.create_bind_group(&w::BindGroupDescriptor {
                label: None,
                layout: &layout,
                entries: &entries,
            })
        };
        let forward = group(&input, &output);
        let passes = if args[2] == Kernel::Diffuse as u32 {
            args[3]
        } else {
            1
        };
        let reverse = (passes > 1).then(|| group(&output, &input));
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let [groups_x, groups_y] = dispatch_shape(items);
        for step in 0..passes {
            let bindings = if step % 2 == 0 {
                &forward
            } else {
                reverse.as_ref()?
            };
            let mut pass = encoder.begin_compute_pass(&Default::default());
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, bindings, &[]);
            pass.dispatch_workgroups(groups_x, groups_y, 1);
        }
        let last = if passes % 2 == 1 { &output } else { &input };
        encoder.copy_buffer_to_buffer(last, 0, &read, 0, size);
        let index = self.queue.submit([encoder.finish()])?;
        let (tx, rx) = mpsc::channel();
        read.map_async(w::MapMode::Read, .., move |result| {
            let _ = tx.send(result);
        });
        self.device
            .poll(w::PollType::Wait {
                submission_index: Some(index),
                timeout: Some(Duration::from_secs(10)),
            })
            .ok()?;
        rx.try_recv().ok()?.ok()?;
        let bytes = read.slice(..).get_mapped_range().ok()?[..n].to_vec();
        read.unmap();
        Some(bytes)
    }
}

#[test]
fn gpu_dispatch_contract() {
    for (items, requested) in [
        (128, [1, 1]),
        (129, [2, 1]),
        (4_194_303, [32_768, 1]),
        (4_194_304, [32_768, 1]),
        (4_194_305, [32_768, 2]),
    ] {
        assert_eq!(dispatch_shape(items), requested);
        let [x, y] = requested;
        let width = x * WORKGROUP_SIZE;
        let stride = GROUPS_PER_ROW * WORKGROUP_SIZE;
        let mut covered = 0;
        for row in 0..y {
            assert_eq!(row * stride, covered);
            covered += width.min(items - covered);
        }
        assert_eq!(covered, items);
        assert!(width * y - covered < stride);
    }
    assert!(include_str!("pixels.wgsl").contains("@workgroup_size(128)"));
    assert!(include_str!("pixels.wgsl").contains("id.x+id.y*(32768u*128u)"));
}

#[test]
fn packed_pixel_parity() {
    use Kernel::*;
    let started = std::time::Instant::now();
    let device = status();
    eprintln!("{} cold {:?}", device, started.elapsed());
    if device["backend"] == "cpu" {
        assert!(std::env::var_os("REVAYAT_REQUIRE_GPU").is_none());
        return;
    }
    if std::env::var_os("REVAYAT_REQUIRE_GPU").is_some() {
        let count = 4_194_305;
        let input: Vec<u8> = (0..count).map(|pixel| (pixel % 251) as u8).collect();
        let mut expected = [0u32; 256];
        for &value in &input {
            expected[value as usize] += 1;
        }
        let actual = run(Histogram, count, &input, &[], &[], 0)
            .expect("GPU dispatch reached the adapter but failed across the row boundary");
        assert_eq!(actual, expected.map(u32::to_le_bytes).concat());
    }
    let width = 257;
    let len = width * 259;
    let input: Vec<_> = (0..len * 3).map(|i| (i * 73 + i / 13) as u8).collect();
    let mask: Vec<_> = (0..len)
        .map(|i| if i % 13 == 0 { 0 } else { 255 })
        .collect();
    let second: Vec<_> = input.iter().map(|v| 255 - v).collect();
    let get = |op, k| run(op, width, &input, &second, &mask, k).unwrap();
    let feather = run(Feather, width, &mask, &[], &[], 2).unwrap();
    assert!(get(FeatherBlend, 2) == run(Blend, width, &input, &second, &feather, 0).unwrap());
    let mono = &input[..len];
    let histogram = run(Histogram, width, mono, &[], &[], 0).unwrap();
    let mut expected = [0u32; 256];
    for &x in mono {
        expected[x as usize] += 1;
    }
    assert_eq!(histogram, expected.map(u32::to_le_bytes).concat());
    let ink = run(Threshold, width, mono, &[], &[], 123).unwrap();
    assert!(
        ink.iter()
            .zip(mono)
            .all(|(&value, &source)| value == if source <= 123 { 255 } else { 0 })
    );
    let fill = run(Fill, width, &input, &[97, 139, 203], &mask, 0).unwrap();
    assert!(fill.iter().enumerate().all(|(i, &v)| v
        == if mask[i / 3] == 0 {
            input[i]
        } else {
            [97, 139, 203][i % 3]
        }));
    assert_eq!(run(Promote, width, &input, &[], &mask, 0).unwrap()[0], 1);
    for channels in 1..=4 {
        for stride in [1, 2] {
            let samples: Vec<_> = (0..len * channels * stride)
                .map(|i| (i * 91) as u8)
                .collect();
            let actual = run(
                Native,
                width,
                &samples,
                &second,
                &mask,
                channels + 16 * (stride - 1),
            )
            .unwrap();
            let mut expected = samples.clone();
            for (i, sample) in expected.chunks_exact_mut(stride).enumerate() {
                let (pixel, channel) = (i / channels, i % channels);
                if mask[pixel] == 0 || channel >= if channels <= 2 { 1 } else { 3 } {
                    continue;
                }
                let paint = second[3 * pixel + channel];
                if stride == 1
                    || (u32::from(u16::from_le_bytes([sample[0], sample[1]])) + 128) / 257
                        != u32::from(paint)
                {
                    sample.fill(paint);
                }
            }
            assert!(actual == expected);
        }
    }
    let blended = run(Blend, width, &input, &second, mono, 0).unwrap();
    assert!(blended.iter().enumerate().all(|(i, &v)| {
        let amount = u32::from(mono[i / 3]);
        u32::from(v)
            == (u32::from(input[i]) * (255 - amount) + u32::from(second[i]) * amount + 127) / 255
    }));
    for invert in [0, 255] {
        let expected: Vec<_> = input
            .as_chunks::<3>()
            .0
            .iter()
            .map(|c| {
                ((4899 * u32::from(c[0]) + 9617 * u32::from(c[1]) + 1868 * u32::from(c[2]) + 8192)
                    >> 14) as u8
                    ^ invert
            })
            .collect();
        assert_eq!(get(Gray, invert as usize), expected);
    }
    let diffs: Vec<_> = input
        .as_chunks::<3>()
        .0
        .iter()
        .zip(second.as_chunks::<3>().0.iter())
        .map(|(a, b)| (0..3).map(|i| a[i].abs_diff(b[i])).max().unwrap())
        .collect();
    let changed: Vec<_> = diffs
        .iter()
        .map(|&v| if v > 182 { 255 } else { 0 })
        .collect();
    assert_eq!(get(Changed, 182), changed);
    let outside: Vec<_> = diffs
        .iter()
        .zip(&mask)
        .filter(|&(_, m)| *m == 0)
        .map(|(v, _)| *v)
        .collect();
    let stats = get(Outside, 182);
    for channels in [1, 2, 3, 4, 6, 8] {
        let original = vec![0; len * channels];
        let mut edited = original.clone();
        edited[0] = 1;
        edited[channels * 14 - 1] = 2;
        let stats = run(OutsideSamples, width, &original, &edited, &mask, channels).unwrap();
        assert_eq!(stats[0], 2);
    }
    assert_eq!(
        u32::from_le_bytes(stats[..4].try_into().unwrap()) as usize,
        outside.iter().filter(|&&v| v > 182).count()
    );
    assert_eq!(
        u32::from_le_bytes(stats[4..].try_into().unwrap()),
        u32::from(*outside.iter().max().unwrap())
    );
    for op in [Replace, Blend] {
        let bytes = get(op, 0);
        assert!(bytes.iter().enumerate().all(|(i, &v)| v
            == if mask[i / 3] == 0 {
                input[i]
            } else {
                second[i]
            }));
    }
    let mut prev = input.clone();
    for step in 1..=3 {
        let mut next = prev.clone();
        for (i, v) in next.iter_mut().enumerate() {
            let p = i / 3;
            if mask[p] == 0 {
                continue;
            }
            let neighbors = [
                if p % width > 0 { i - 3 } else { i },
                if p % width + 1 < width { i + 3 } else { i },
                if p >= width { i - width * 3 } else { i },
                if p + width < len { i + width * 3 } else { i },
            ];
            *v = ((neighbors.iter().map(|&j| u16::from(prev[j])).sum::<u16>() + 2) / 4) as u8;
        }
        assert!(get(Diffuse, step) == next);
        prev = next;
    }
    for op in [Erode, Dilate, Disc, Feather] {
        let actual = run(op, width, &mask, &[], &[], 3).unwrap();
        for (p, &v) in actual.iter().enumerate() {
            let (x, y) = (p % width, p / width);
            let mut nearest = 3.min(x + 1).min(y + 1).min(width - x).min(len / width - y);
            let mut expected = if op == Erode { 255 } else { 0 };
            for row in y.saturating_sub(3)..=(y + 3).min(len / width - 1) {
                for col in x.saturating_sub(3)..=(x + 3).min(width - 1) {
                    let d = mask[row * width + col];
                    let (dx, dy) = (x.abs_diff(col), y.abs_diff(row));
                    if d == 0 {
                        nearest = nearest.min(dx.max(dy));
                    }
                    if op == Erode {
                        expected = expected.min(d);
                    } else if op != Disc || dx * dx + dy * dy <= 9 {
                        expected = expected.max(d);
                    }
                }
            }
            if op == Feather {
                expected = (nearest * 85) as u8;
            }
            assert_eq!(v, expected, "pixel {p}");
        }
    }
}
