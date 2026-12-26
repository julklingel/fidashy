//! The models to choose from, and which of them suits this computer.
//!
//! All of them belong to one family, so that they read the same kind of request. A model from
//! elsewhere may expect another one and would answer nonsense.

use std::fs;
use std::path::PathBuf;

use super::Ai;
use super::download::size;
use super::model::{AiStatus, Fit, ModelStatus};
use crate::core::error::{AppError, AppResult};

pub struct Model<'a> {
    /// Stays the same when the file gets a newer version.
    pub id: &'a str,
    pub name: &'a str,
    pub description: &'a str,
    pub file: &'a str,
    /// Names a fixed version, because the checksum only fits that one.
    pub url: &'a str,
    pub size: u64,
    /// SHA-256 of the file. Another one is never used, wherever it came from.
    pub checksum: &'a str,
    /// Memory that the model takes while it runs. Measured on a processor, except for the largest
    /// one, which is an estimate.
    pub needed_memory: u64,
    /// Whether answers come fast enough without a graphics chip.
    pub is_light: bool,
}

const GIB: u64 = 1 << 30;

/// From small to large.
pub const MODELS: [Model<'static>; 4] = [
    Model {
        id: "qwen3.5-2b",
        name: "Qwen3.5-2B",
        description: "For computers with little memory. Often wrong when it sorts rows or answers questions.",
        file: "Qwen3.5-2B-Q4_K_M.gguf",
        url: "https://huggingface.co/unsloth/Qwen3.5-2B-GGUF/resolve/f6d5376be1edb4d416d56da11e5397a961aca8ae/Qwen3.5-2B-Q4_K_M.gguf",
        size: 1_280_835_840,
        checksum: "aaf42c8b7c3cab2bf3d69c355048d4a0ee9973d48f16c731c0520ee914699223",
        needed_memory: 5 * GIB / 2,
        is_light: true,
    },
    Model {
        id: "qwen3.5-4b",
        name: "Qwen3.5-4B",
        description: "A good balance of speed and quality.",
        file: "Qwen3.5-4B-Q4_K_M.gguf",
        url: "https://huggingface.co/unsloth/Qwen3.5-4B-GGUF/resolve/e87f176479d0855a907a41277aca2f8ee7a09523/Qwen3.5-4B-Q4_K_M.gguf",
        size: 2_740_937_888,
        checksum: "00fe7986ff5f6b463e62455821146049db6f9313603938a70800d1fb69ef11a4",
        needed_memory: 5 * GIB,
        is_light: true,
    },
    Model {
        id: "qwen3.5-9b",
        name: "Qwen3.5-9B",
        description: "Understands more than the smaller ones, and takes about twice as long.",
        file: "Qwen3.5-9B-Q4_K_M.gguf",
        url: "https://huggingface.co/unsloth/Qwen3.5-9B-GGUF/resolve/3885219b6810b007914f3a7950a8d1b469d598a5/Qwen3.5-9B-Q4_K_M.gguf",
        size: 5_680_522_464,
        checksum: "03b74727a860a56338e042c4420bb3f04b2fec5734175f4cb9fa853daf52b7e8",
        needed_memory: 10 * GIB,
        is_light: false,
    },
    Model {
        id: "qwen3.6-35b-a3b",
        name: "Qwen3.6-35B-A3B",
        description: "The most capable one, for computers with a lot of memory.",
        file: "Qwen3.6-35B-A3B-UD-Q4_K_M.gguf",
        url: "https://huggingface.co/unsloth/Qwen3.6-35B-A3B-GGUF/resolve/a483e9e6cbd595906af30beda3187c2663a1118c/Qwen3.6-35B-A3B-UD-Q4_K_M.gguf",
        size: 22_134_528_992,
        checksum: "ac0e2c1189e055faa36eff361580e79c5bd6f8e76bffb4ce547f167d53e31a61",
        needed_memory: 28 * GIB,
        is_light: false,
    },
];

/// Has the id of the model that the user chose.
const CHOICE: &str = "chosen-model";

/// What the system, a browser and Fidashy itself need. Computers report a bit less memory than
/// they are sold with.
const RESERVE: u64 = 5 * GIB;

/// Whether this build can use the graphics chip. Every Mac with an Apple chip has a fast one that
/// shares the memory with the processor.
const IS_ACCELERATED: bool = cfg!(all(target_os = "macos", target_arch = "aarch64"));

pub fn find(id: &str) -> AppResult<&'static Model<'static>> {
    MODELS
        .iter()
        .find(|model| model.id == id)
        .ok_or_else(|| AppError::NotFound("Fidashy does not know this AI model.".into()))
}

fn fit(model: &Model, memory: u64, is_accelerated: bool) -> Fit {
    // macOS lets the graphics chip use about two thirds of the memory.
    let is_too_large = model.needed_memory + RESERVE > memory
        || is_accelerated && model.needed_memory > memory / 3 * 2;
    match is_too_large {
        true => Fit::TooLarge,
        false if is_accelerated || model.is_light => Fit::Good,
        false => Fit::Slow,
    }
}

/// The largest model that runs well.
fn recommend(memory: u64, is_accelerated: bool) -> Option<&'static Model<'static>> {
    MODELS.iter().rev().find(|model| fit(model, memory, is_accelerated) == Fit::Good)
}

impl Ai {
    pub fn status(&self) -> AiStatus {
        let mut system = sysinfo::System::new();
        system.refresh_memory();
        let memory = system.total_memory();
        let models = MODELS
            .iter()
            .map(|model| ModelStatus {
                id: model.id.into(),
                name: model.name.into(),
                description: model.description.into(),
                is_installed: self.path(model).exists(),
                size: model.size,
                downloaded: size(&self.partial_path(model)),
                needed_memory: model.needed_memory,
                fit: fit(model, memory, IS_ACCELERATED),
            })
            .collect();
        AiStatus {
            models,
            chosen: self.chosen().map(|model| model.id.into()),
            recommended: recommend(memory, IS_ACCELERATED).map(|model| model.id.into()),
            memory,
            is_accelerated: IS_ACCELERATED,
        }
    }

    /// The path of the model that does the work.
    pub fn installed(&self) -> AppResult<PathBuf> {
        self.chosen()
            .map(|model| self.path(model))
            .ok_or_else(|| AppError::invalid("Download an AI model first."))
    }

    /// Lets another model do the work. Whatever is running keeps its model.
    pub fn choose(&self, id: &str) -> AppResult<()> {
        let model = find(id)?;
        if !self.path(model).exists() {
            return Err(AppError::invalid(format!("Download {} first.", model.name)));
        }
        fs::write(self.folder.join(CHOICE), model.id)?;
        Ok(())
    }

    /// Without a choice, or if that model is gone, the largest one that runs well on this computer
    /// takes over.
    fn chosen(&self) -> Option<&'static Model<'static>> {
        let installed: Vec<_> = MODELS.iter().filter(|model| self.path(model).exists()).collect();
        let choice = fs::read_to_string(self.folder.join(CHOICE)).unwrap_or_default();
        let runs_well = |model: &&&Model| model.is_light || IS_ACCELERATED;
        installed
            .iter()
            .find(|model| model.id == choice.trim())
            .or_else(|| installed.iter().rev().find(runs_well))
            .or(installed.first())
            .copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recommends_what_the_computer_can_run() {
        let best = |gib, is_accelerated| recommend(gib * GIB, is_accelerated).map(|model| model.id);
        assert_eq!(best(4, false), None);
        for (gib, on_processor, on_mac) in [
            (8, "qwen3.5-2b", "qwen3.5-2b"),
            (16, "qwen3.5-4b", "qwen3.5-9b"),
            (32, "qwen3.5-4b", "qwen3.5-9b"),
            (64, "qwen3.5-4b", "qwen3.6-35b-a3b"),
        ] {
            assert_eq!(best(gib, false), Some(on_processor), "{gib} GB");
            assert_eq!(best(gib, true), Some(on_mac), "{gib} GB Mac");
        }
        assert_eq!(fit(&MODELS[2], 16 * GIB, false), Fit::Slow);
        assert_eq!(fit(&MODELS[3], 16 * GIB, false), Fit::TooLarge);
    }

    #[test]
    fn works_with_the_chosen_model() {
        let folder = tempfile::tempdir().unwrap();
        let ai = Ai::new(folder.path().into());
        let install = |index: usize| fs::write(ai.path(&MODELS[index]), "").unwrap();
        let chosen = || ai.status().chosen;
        assert_eq!(chosen(), None);
        assert!(ai.installed().is_err());
        assert!(ai.choose(MODELS[0].id).is_err());

        install(1);
        assert_eq!(chosen().as_deref(), Some(MODELS[1].id));
        install(0);
        ai.choose(MODELS[0].id).unwrap();
        assert_eq!(ai.installed().unwrap(), ai.path(&MODELS[0]));
        // The choice also counts after a restart.
        assert_eq!(Ai::new(folder.path().into()).status().chosen.as_deref(), Some(MODELS[0].id));

        ai.remove(MODELS[0].id).unwrap();
        assert_eq!(chosen().as_deref(), Some(MODELS[1].id));
        ai.remove(MODELS[1].id).unwrap();
        assert_eq!(chosen(), None);
        assert!(ai.choose("unknown").is_err() && ai.remove("unknown").is_err());
    }

    /// Takes several minutes. Run it after a change to the list.
    #[test]
    #[ignore = "downloads the smallest model"]
    fn downloads_a_real_model() {
        let folder = tempfile::tempdir().unwrap();
        let ai = Ai::new(folder.path().into());
        assert!(ai.download(MODELS[0].id, |_| {}).unwrap());
        assert_eq!(ai.status().chosen.as_deref(), Some(MODELS[0].id));
    }
}
