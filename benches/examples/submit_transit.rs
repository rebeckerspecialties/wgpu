//! Compare empty submissions with submissions whose command buffers need
//! barriers between them: each draws to a texture and then copies from it.
//! Run with `cargo run -p wgpu-benchmark --example submit_transit --release`.

use std::time::Instant;

fn main() {
    let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
    desc.backends = wgpu::Backends::from_env().unwrap_or(wgpu::Backends::PRIMARY);
    let instance = wgpu::Instance::new(desc);
    let adapter = pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
    let info = adapter.get_info();
    println!("adapter={}", info.name);
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
    let color = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: 32,
            height: 32,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        texture_binding_view_dimension: None,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = color.create_view(&Default::default());
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 256 * 32,
        usage: wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    for mode in ["empty", "color"] {
        let mut submit_ns: Vec<_> = (0..320)
            .map(|_| {
                let buffers: Vec<_> = (0..8)
                    .map(|_| {
                        let mut enc = device.create_command_encoder(&Default::default());
                        if mode == "color" {
                            enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                                    view: &view,
                                    depth_slice: None,
                                    resolve_target: None,
                                    ops: wgpu::Operations {
                                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                                        store: wgpu::StoreOp::Store,
                                    },
                                })],
                                ..Default::default()
                            });
                            enc.copy_texture_to_buffer(
                                color.as_image_copy(),
                                wgpu::TexelCopyBufferInfo {
                                    buffer: &readback,
                                    layout: wgpu::TexelCopyBufferLayout {
                                        offset: 0,
                                        bytes_per_row: Some(256),
                                        rows_per_image: None,
                                    },
                                },
                                color.size(),
                            );
                        }
                        enc.finish()
                    })
                    .collect();
                let begin = Instant::now();
                queue.submit(buffers);
                let ns = begin.elapsed().as_nanos();
                device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
                ns
            })
            .skip(40)
            .collect();
        submit_ns.sort_unstable();
        println!(
            "{mode}: batch=8 n={} p50_us={:.2} p95_us={:.2}",
            submit_ns.len(),
            submit_ns[submit_ns.len() / 2] as f64 / 1000.0,
            submit_ns[submit_ns.len() * 95 / 100] as f64 / 1000.0
        );
    }
}
