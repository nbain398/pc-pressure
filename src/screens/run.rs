//! Runs the tests in order (GPU, then CPU on one thread, then on all threads) and shows
//! their progress.

use super::{Context, Nav};
use crate::bench::cpu::{self, CpuTest};
use crate::bench::gpu::{self, GpuTest, Phase};
use crate::bench::{CpuResult, GpuResult, Length, RunResult};
use crate::color::{Color, palette};
use crate::input::{Action, Input};
use crate::ui::painter::{DESIGN_HEIGHT, DESIGN_WIDTH};
use crate::ui::widgets;
use crate::ui::{Align, Painter, Rect, TextStyle, Vec2, Weight};

/// How long each update may keep feeding the GPU before the window redraws.
const GPU_BUDGET: web_time::Duration = web_time::Duration::from_millis(14);

enum Stage {
    Gpu(Box<GpuTest>),
    CpuSingle {
        gpu: GpuResult,
        test: CpuTest,
    },
    CpuMulti {
        gpu: GpuResult,
        single: CpuResult,
        test: CpuTest,
    },
    Failed(&'static str),
}

pub struct Run {
    length: Length,
    stage: Stage,
}

impl Run {
    pub fn new(device: &wgpu::Device, surface_format: wgpu::TextureFormat, length: Length) -> Self {
        Self {
            length,
            stage: Stage::Gpu(Box::new(GpuTest::new(device, surface_format, length))),
        }
    }

    pub fn gpu_test(&self) -> Option<&GpuTest> {
        match &self.stage {
            Stage::Gpu(test) => Some(test),
            _ => None,
        }
    }

    fn stage_count() -> usize {
        if cpu::threads_available() { 3 } else { 2 }
    }

    fn start_cpu(&self, threads: usize) -> CpuTest {
        CpuTest::start(threads, self.length.cpu_warmup(), self.length.cpu_measure())
    }

    pub fn update(&mut self, cx: &mut Context, device: &wgpu::Device, queue: &wgpu::Queue) -> Nav {
        let next = match &mut self.stage {
            Stage::Gpu(test) => {
                test.pump(device, queue, GPU_BUDGET);
                if test.phase() != Phase::Done {
                    return Nav::Stay;
                }
                match test.result() {
                    Some(gpu) => Stage::CpuSingle {
                        gpu,
                        test: self.start_cpu(1),
                    },
                    None => Stage::Failed("The GPU test didn't finish any frames."),
                }
            }
            Stage::CpuSingle { gpu, test } => {
                let Some(single) = test.update() else {
                    return Nav::Stay;
                };
                let gpu = *gpu;
                if cpu::threads_available() {
                    Stage::CpuMulti {
                        gpu,
                        single,
                        test: self.start_cpu(cpu::thread_count()),
                    }
                } else {
                    cx.last_result = Some(RunResult {
                        length: self.length,
                        gpu,
                        cpu_single: single,
                        cpu_multi: None,
                    });
                    return Nav::Results;
                }
            }
            Stage::CpuMulti { gpu, single, test } => {
                let Some(multi) = test.update() else {
                    return Nav::Stay;
                };
                cx.last_result = Some(RunResult {
                    length: self.length,
                    gpu: *gpu,
                    cpu_single: *single,
                    cpu_multi: Some(multi),
                });
                return Nav::Results;
            }
            Stage::Failed(_) => return Nav::Stay,
        };
        self.stage = next;
        Nav::Stay
    }

    pub fn input(&mut self, input: Input) -> Nav {
        match (&self.stage, input) {
            (_, Input::Action(Action::Back))
            | (Stage::Failed(_), Input::Action(Action::Select)) => Nav::Menu,
            _ => Nav::Stay,
        }
    }

    pub fn draw(&mut self, p: &mut Painter, cx: &Context) {
        match &self.stage {
            Stage::Gpu(test) => draw_gpu_hud(p, test),
            Stage::CpuSingle { test, .. } => self.draw_cpu(p, cx, test, 2),
            Stage::CpuMulti { test, .. } => self.draw_cpu(p, cx, test, 3),
            Stage::Failed(message) => {
                widgets::backdrop(p, cx.time, 0.5);
                widgets::header(p, "Test stopped");
                p.text(
                    message,
                    Vec2::new(64.0, 140.0),
                    TextStyle::new(18.0, Weight::Regular, palette::text_dim()),
                );
                widgets::hints(p, &[("Enter", "Main menu")]);
            }
        }
    }

    fn draw_cpu(&self, p: &mut Painter, cx: &Context, test: &CpuTest, stage: usize) {
        widgets::backdrop(p, cx.time, 1.0);
        let center = Vec2::new(DESIGN_WIDTH / 2.0, 260.0);
        // The core runs hotter the harder the processor is working.
        let heat = (test.threads() as f32 / cpu::thread_count() as f32).clamp(0.4, 1.0);
        widgets::core(
            p,
            center,
            46.0 + 14.0 * heat,
            1.0,
            cx.time * (2.0 + 4.0 * heat),
        );

        let title = if test.threads() == 1 {
            "Single-core".to_string()
        } else {
            format!("Multi-core · {} threads", test.threads())
        };
        stage_label(p, stage, Self::stage_count(), "CPU TEST");
        p.text(
            &title,
            Vec2::new(center.x, 380.0),
            TextStyle::new(30.0, Weight::SemiBold, palette::text()).align(Align::Center),
        );
        let psi = CpuResult {
            units_per_second: test.live_rate(),
            threads: test.threads(),
        }
        .psi();
        let score = if psi == 0 {
            "Warming up…".to_string()
        } else {
            format!("{} PSI", widgets::thousands(psi))
        };
        p.text(
            &score,
            Vec2::new(center.x, 428.0),
            TextStyle::new(22.0, Weight::Regular, palette::accent()).align(Align::Center),
        );
        let seconds_left = ((1.0 - test.progress())
            * (self.length.cpu_warmup() + self.length.cpu_measure()).as_secs_f32())
        .ceil()
        .max(0.0);
        progress_footer(p, test.progress(), seconds_left as u64);
    }
}

fn stage_label(p: &mut Painter, stage: usize, total: usize, name: &str) {
    p.text(
        &format!("{name}  ·  STAGE {stage} OF {total}"),
        Vec2::new(64.0, 44.0),
        TextStyle::new(13.0, Weight::Bold, palette::accent()).tracking(3.0),
    );
}

fn progress_footer(p: &mut Painter, value: f32, seconds_left: u64) {
    let bar = Rect::new(64.0, DESIGN_HEIGHT - 70.0, DESIGN_WIDTH - 128.0, 8.0);
    widgets::progress_bar(p, bar, value);
    let style = TextStyle::new(14.0, Weight::Regular, palette::text_dim());
    p.text("Esc to stop", Vec2::new(64.0, DESIGN_HEIGHT - 52.0), style);
    p.text(
        &format!("{seconds_left} s left"),
        Vec2::new(DESIGN_WIDTH - 64.0, DESIGN_HEIGHT - 52.0),
        style.align(Align::Right),
    );
}

/// The overlay on top of the GPU test's frames.
fn draw_gpu_hud(p: &mut Painter, test: &GpuTest) {
    let shade = Color::hex(0x05_0608).alpha(0.72);
    p.rect(Rect::new(40.0, 28.0, 360.0, 112.0), shade, 14.0);
    stage_label(p, 1, Run::stage_count(), "GPU TEST");
    let status = match test.phase() {
        Phase::WarmingUp => "Warming up",
        Phase::Measuring => "Measuring",
        Phase::Finishing | Phase::Done => "Finishing",
    };
    p.text(
        &format!("{status} · {}×{}", gpu::WIDTH, gpu::HEIGHT),
        Vec2::new(64.0, 66.0),
        TextStyle::new(15.0, Weight::Regular, palette::text_dim()),
    );
    let fps = test.live_fps();
    p.text(
        &if fps > 0.0 {
            format!("{fps:.0} fps")
        } else {
            "—".to_string()
        },
        Vec2::new(64.0, 88.0),
        TextStyle::new(28.0, Weight::SemiBold, palette::text()),
    );

    p.rect(
        Rect::new(40.0, DESIGN_HEIGHT - 92.0, DESIGN_WIDTH - 80.0, 64.0),
        shade,
        14.0,
    );
    progress_footer(p, test.progress(), test.seconds_left());
}
