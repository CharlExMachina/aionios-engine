use crate::{Entry, Mode, Running};
use aion_capture::take::{MAX_PAYLOAD, MAX_SEGMENTS, Segment, Take};
use aion_core::world::Catalog;
use aion_scene::Input;
use anyhow::{Context, Result, ensure};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Activation(u64);

impl Activation {
    pub fn id(self) -> u64 {
        self.0
    }
}

struct Mark {
    bytes: usize,
    first: u64,
    segments: Vec<Segment>,
}

pub struct Host<R> {
    catalog: Catalog<Entry>,
    active: Box<dyn Running>,
    resources: R,
    generation: Activation,
    renderer: String,
    build: String,
    mark: Option<Mark>,
}

impl<R> Host<R> {
    pub fn open(
        catalog: Catalog<Entry>,
        scene: Option<&str>,
        mode: Mode<'_>,
        renderer: &str,
        build: &str,
        prepare: impl FnOnce(&mut dyn Running) -> Result<R>,
    ) -> Result<Self> {
        let mut active = catalog.resolve(scene)?.open(mode)?;
        let resources = prepare(active.as_mut())?;
        Ok(Self {
            catalog,
            active,
            resources,
            generation: Activation(1),
            renderer: renderer.into(),
            build: build.into(),
            mark: None,
        })
    }

    pub fn generation(&self) -> Activation {
        self.generation
    }
    pub fn catalog(&self) -> &Catalog<Entry> {
        &self.catalog
    }
    pub fn active(&self) -> &dyn Running {
        self.active.as_ref()
    }
    pub fn parts(&mut self) -> (&mut dyn Running, &mut R) {
        (self.active.as_mut(), &mut self.resources)
    }

    pub fn input(&mut self, generation: Activation, event: Input) -> Result<()> {
        ensure!(self.generation == generation, "input from inactive scene");
        self.active.input(event)
    }

    pub fn switch(
        &mut self,
        scene: &str,
        mode: Mode<'_>,
        prepare: impl FnOnce(&mut dyn Running) -> Result<R>,
    ) -> Result<Activation> {
        let generation = Activation(
            self.generation
                .0
                .checked_add(1)
                .context("activation counter exhausted")?,
        );
        let mut next = self.catalog.resolve(Some(scene))?.open(mode)?;
        let resources = prepare(next.as_mut())?;
        let segment = self.current_segment()?;
        if let Some(mark) = &mut self.mark {
            if let Some(segment) = segment {
                let bytes = mark
                    .bytes
                    .checked_add(segment.encoded_size()?)
                    .context("take size overflow")?;
                ensure!(
                    bytes < MAX_PAYLOAD && mark.segments.len() + 1 < MAX_SEGMENTS,
                    "take is full. Save it before switching scenes"
                );
                mark.bytes = bytes;
                mark.segments.push(segment);
            }
            mark.first = next.tick() + 1;
        }
        self.resources = resources;
        self.active = next;
        self.generation = generation;
        Ok(generation)
    }

    pub fn begin(&mut self) -> Result<()> {
        ensure!(self.mark.is_none(), "recording already active");
        if self.active.truncated() {
            self.active.begin()?;
        }
        self.mark = Some(Mark {
            bytes: 0,
            first: self.active.tick() + 1,
            segments: Vec::new(),
        });
        Ok(())
    }

    pub fn recording(&self) -> bool {
        self.mark.is_some()
    }

    fn current_segment(&self) -> Result<Option<Segment>> {
        if let Some(mark) = &self.mark
            && self.active.tick() >= mark.first
        {
            let part = self.active.seal(&self.renderer, &self.build)?;
            return Ok(Some(part.cut(mark.first, self.active.tick() + 1)?));
        }
        Ok(None)
    }

    pub fn cancel(&mut self) {
        self.mark = None;
    }

    pub fn finish<T>(&mut self, publish: impl FnOnce(Take) -> Result<T>) -> Result<T> {
        if self.recording() && self.active.truncated() {
            self.cancel();
            anyhow::bail!("recording exceeded the history limit. Start a new take")
        }
        let mark = self.mark.as_ref().context("no recording in progress")?;
        let mut segments = mark.segments.clone();
        if let Some(segment) = self.current_segment()? {
            segments.push(segment);
        }
        let result = publish(Take::new(segments)?)?;
        self.mark = None;
        Ok(result)
    }

    pub fn stop(&mut self) -> Result<Take> {
        self.finish(Ok)
    }
}
