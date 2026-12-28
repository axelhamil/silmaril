use std::time::Duration;

use silmaril_settings::{Block, Color, Settings, SourceRange};

use crate::anime4k::Loader;
use crate::grade::{Grading, has_grade};
use crate::layout::Size;
use crate::local::{LocalContrast, has_local};
use crate::neural::{Engine, conditionings};
use crate::passes::{Draw, Exchange};
use crate::plan::{Plan, has_noise_to_remove};
use crate::recorder::Recorder;
use crate::split::{Split, is_split};
use crate::stability::Stability;
use crate::targets::{Slot, Targets};
use crate::timer::Stage;
use crate::upscale::{Picture, Upscale};

/// Everything between the captured frame and the picture ready to present.
pub(crate) struct Processing<'a> {
    pub settings: &'a Settings,
    pub plan: &'a Plan,
    pub targets: &'a mut Targets,
    pub upscale: &'a mut dyn Upscale,
    pub restore: Option<&'a mut Loader>,
    pub stability: &'a mut Stability,
    pub split: &'a mut Split,
    pub local: &'a mut LocalContrast,
    pub grading: Option<&'a Grading>,
}

impl Processing<'_> {
    /// Brings `frame` back to `source`, the size of its video, then through the blocks of the plan.
    ///
    /// Returns what to present, and the GPU time of the network. When it fails, the picture is the one without it.
    pub fn run(
        &mut self,
        recorder: &mut Recorder<'_>,
        frame: Picture,
        source: Size,
        mut engine: Option<&mut Engine>,
    ) -> (wgpu::TextureView, anyhow::Result<Duration>) {
        let mut picture = frame;
        let mut neural = Ok(Duration::ZERO);

        let is_limited = self.settings.enabled && self.settings.source_range == SourceRange::Limited;
        if picture.size != source || is_limited {
            picture = self.step(recorder, Draw::ToSource, Slot::Source, source, &picture);
        }
        for (block, _) in &self.plan.steps {
            recorder.enter(Stage::Block(*block));
            picture = match block {
                Block::Denoise => self.clean(recorder, picture),
                Block::Restore => self.restore(recorder, picture),
                Block::Neural => {
                    let (enhanced, time) = self.enhance(recorder, picture, engine.take());
                    neural = time;
                    enhanced
                }
                Block::Deband => self.filter(recorder, Draw::Deband, Slot::Debanded, &picture),
                Block::Upscale => self.scale(recorder, picture),
                Block::Sharpness => self.filter(recorder, Draw::Sharpness, Slot::Sharpened, &picture),
                Block::Color => self.grade(recorder, picture),
            };
        }

        (picture.view, neural)
    }

    fn clean(&mut self, recorder: &mut Recorder<'_>, mut picture: Picture) -> Picture {
        if has_noise_to_remove(&self.settings.detail) {
            picture = self.filter(recorder, Draw::Denoise, Slot::Denoised, &picture);
        }
        if self.settings.detail.edge_smoothing > 0.0 {
            picture = self.filter(recorder, Draw::SmoothEdges, Slot::Smoothed, &picture);
        }
        picture
    }

    /// The usual colors first, so that a curve or a look works on what they give.
    fn grade(&mut self, recorder: &mut Recorder<'_>, mut picture: Picture) -> Picture {
        if self.settings.color != Color::default() {
            picture = self.filter(recorder, Draw::Color, Slot::Graded, &picture);
        }
        if has_local(&self.settings.local) {
            picture.view = self.local.record(recorder, &picture.view, picture.size);
        }
        if let Some(grading) = self.grading.filter(|_| has_grade(self.settings)) {
            let graded = self.targets.get(recorder.device(), Slot::FinelyGraded, picture.size);
            grading.record(recorder, &picture.view, &graded);
            picture.view = graded;
        }
        picture
    }

    fn restore(&mut self, recorder: &mut Recorder<'_>, picture: Picture) -> Picture {
        match self.restore.as_mut().and_then(|loader| loader.network()) {
            Some(network) => network.record(recorder, &picture),
            None => picture,
        }
    }

    fn scale(&mut self, recorder: &mut Recorder<'_>, mut picture: Picture) -> Picture {
        let output = self.plan.output;
        if self.upscale.has_work(picture.size, output) {
            picture = self.upscale.record(recorder, self.targets, &picture, output);
        }

        if picture.size == output {
            return picture;
        }
        self.step(recorder, Draw::ToOutput, Slot::Resized, output, &picture)
    }

    fn enhance(
        &mut self,
        recorder: &mut Recorder<'_>,
        picture: Picture,
        engine: Option<&mut Engine>,
    ) -> (Picture, anyhow::Result<Duration>) {
        let Some(engine) = engine else { return (picture, Ok(Duration::ZERO)) };

        match self.enhance_with(engine, recorder, &picture) {
            Ok((enhanced, time)) => (enhanced, Ok(time)),
            Err(error) => (picture, Err(error)),
        }
    }

    fn enhance_with(
        &mut self,
        engine: &mut Engine,
        recorder: &mut Recorder<'_>,
        picture: &Picture,
    ) -> anyhow::Result<(Picture, Duration)> {
        let work = if engine.key.size == picture.size {
            picture.view.clone()
        } else {
            self.step(recorder, Draw::ToWork, Slot::Work, engine.key.size, picture).view
        };

        let time = self.run_network(engine, recorder, &work)?;
        let blended = self.blend(engine, recorder, picture, &work)?;
        Ok((blended, time))
    }

    /// Runs the network on `work` as many times as the settings ask, and returns the GPU time of them all.
    fn run_network(
        &mut self,
        engine: &mut Engine,
        recorder: &mut Recorder<'_>,
        work: &wgpu::TextureView,
    ) -> anyhow::Result<Duration> {
        let neural = &self.settings.neural;
        let [first, others] = conditionings(self.settings);
        let pictures = recorder.passes().bind_pictures(recorder.device(), work, work);
        let mut elapsed = Duration::ZERO;

        for pass in 0..neural.passes {
            let is_first = pass == 0;
            let exchange = if is_first { Exchange::Fill } else { Exchange::FeedBack };
            recorder.compute(recorder.passes().exchange(exchange), &[&pictures, &engine.writable], engine.key.size);
            if is_first {
                self.stability.show(recorder, &pictures);
            }
            recorder.submit_and_wait()?;

            if is_first {
                self.stability.start()?;
            }
            let run = engine.run(if is_first { &first } else { &others })?;
            recorder.add_engine_time("network", run);
            elapsed += run;
            recorder.see_other_queue();
        }

        Ok(elapsed)
    }

    /// Puts what the network changed in `work` back into `picture`, at the size of the latter.
    fn blend(
        &mut self,
        engine: &Engine,
        recorder: &mut Recorder<'_>,
        picture: &Picture,
        work: &wgpu::TextureView,
    ) -> anyhow::Result<Picture> {
        let passes = recorder.passes();
        let blended = self.targets.get(recorder.device(), Slot::Blended, picture.size);

        let steady = self.stability.record(recorder, work, &engine.readable)?;
        let change = if is_split(&self.settings.change) {
            let whole = steady.unwrap_or_else(|| {
                let whole = self.targets.get(recorder.device(), Slot::Change, engine.key.size);
                recorder.draw(passes.draw(Draw::TakeChange), work, work, &whole, &[&engine.readable]);
                whole
            });
            Some(self.split.record(recorder, &whole, engine.key.size))
        } else {
            steady
        };

        match change {
            Some(change) => recorder.draw(passes.draw(Draw::BlendSteady), &picture.view, &change, &blended, &[]),
            None => recorder.draw(passes.draw(Draw::Blend), &picture.view, work, &blended, &[&engine.readable]),
        }
        Ok(Picture { view: blended, size: picture.size })
    }

    /// A pass that keeps the size of the picture.
    fn filter(&mut self, recorder: &mut Recorder<'_>, draw: Draw, slot: Slot, picture: &Picture) -> Picture {
        self.step(recorder, draw, slot, picture.size, picture)
    }

    fn step(&mut self, recorder: &mut Recorder<'_>, draw: Draw, slot: Slot, size: Size, picture: &Picture) -> Picture {
        let view = self.targets.get(recorder.device(), slot, size);
        recorder.draw(recorder.passes().draw(draw), &picture.view, &picture.view, &view, &[]);
        Picture { view, size }
    }
}
