//! Graphics cards and engines for the output windows. Some drivers fail or crash, and some
//! computers have two cards of which only one can draw on the projector. An output that dies
//! before its first picture is started again in another way.
use serde::{Deserialize, Serialize};
use std::sync::Mutex;

/// The way an output process has to draw, given by the main one.
pub const VAR: &str = "LUMINA_OUTPUT_ENGINE";
/// The output could not draw. Another way may.
pub const FAILED: i32 = 4;
/// The window cannot be transparent, which OBS needs.
pub const OPAQUE: i32 = 3;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Card {
    pub name: String,
    pub vendor: u32,
    pub device: u32,
}
impl Card {
    pub fn of(info: &wgpu::AdapterInfo) -> Self {
        Self {
            name: info.name.trim().into(),
            vendor: info.vendor,
            device: info.device,
        }
    }
    /// Metal gives no numbers and OpenGL only the maker.
    pub fn same(&self, v: &Self) -> bool {
        if self.vendor == 0 || v.vendor == 0 {
            self.name == v.name
        } else if self.device == 0 || v.device == 0 {
            self.vendor == v.vendor
        } else {
            (self.vendor, self.device) == (v.vendor, v.device)
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Engine {
    /// The first one that works, as wgpu chooses.
    #[default]
    Any,
    Vulkan,
    Dx12,
    Gl,
    /// The one of Windows that draws without a card.
    Processor,
}
impl Engine {
    pub fn backends(self) -> wgpu::Backends {
        match self {
            Self::Any => wgpu::Backends::all(),
            Self::Vulkan => wgpu::Backends::VULKAN,
            Self::Dx12 | Self::Processor => wgpu::Backends::DX12,
            Self::Gl => wgpu::Backends::GL,
        }
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Attempt {
    pub engine: Engine,
    pub card: Option<Card>,
}
/// The one this output process has to use.
pub fn current() -> Attempt {
    std::env::var(VAR)
        .ok()
        .and_then(|v| serde_json::from_str(&v).ok())
        .unwrap_or_default()
}
/// Every way to draw, best first. The start of the list does not depend on `cards`, so
/// they are only looked for after a failure.
pub fn order(
    chosen: Option<&Card>,
    good: Option<&Attempt>,
    cards: &[Card],
    transparent: bool,
    windows: bool,
) -> Vec<Attempt> {
    let with = |engine, card: Option<&Card>| Attempt {
        engine,
        card: card.cloned(),
    };
    let mut all: Vec<Attempt> = good.cloned().into_iter().collect();
    if chosen.is_some() {
        all.push(with(Engine::Any, chosen));
        if windows && !transparent {
            all.push(with(Engine::Dx12, chosen));
        }
    }
    all.push(Attempt::default());
    let several = cards.len() > 1;
    if windows {
        // DirectX windows are always opaque.
        if !transparent {
            if several {
                all.extend(cards.iter().map(|c| with(Engine::Dx12, Some(c))));
            } else {
                all.push(with(Engine::Dx12, None));
            }
        }
        if several {
            all.extend(cards.iter().map(|c| with(Engine::Vulkan, Some(c))));
        }
        all.push(with(Engine::Gl, None));
        if !transparent {
            all.push(with(Engine::Processor, None));
        }
    } else if several {
        all.extend(cards.iter().map(|c| with(Engine::Any, Some(c))));
    }
    let mut list = Vec::with_capacity(all.len());
    for a in all {
        if !list.contains(&a) {
            list.push(a);
        }
    }
    list
}
/// Whether an output that ended has to be opened in another way.
pub fn retry(drew: bool, ok: bool, code: Option<i32>) -> bool {
    // A normal end is a closed window or a missing monitor.
    !drew && !ok && code != Some(OPAQUE)
}

static CARDS: Mutex<Vec<Card>> = Mutex::new(vec![]);
/// Cards found the last time.
pub fn known() -> Vec<Card> {
    CARDS.lock().unwrap().clone()
}
/// Look for the cards. Slow: never on the interface thread. It happens in another process,
/// because a broken driver can close the one that asks.
pub fn discover() -> Vec<Card> {
    let ask = |arg: &str| -> Option<Vec<Card>> {
        let out = lumina::clips::quiet(std::env::current_exe().ok()?)
            .env_remove("LUMINA_CLOUD_KEY")
            .args(["--cards", arg])
            .output()
            .ok()?;
        serde_json::from_slice(&out.stdout).ok()
    };
    #[allow(unused_mut)]
    let mut found = ask("all")
        .or_else(|| cfg!(windows).then(|| ask("dx12")).flatten())
        .unwrap_or_default();
    #[cfg(debug_assertions)]
    if let Ok(name) = std::env::var("LUMINA_FAKE_CARD") {
        found.push(Card {
            name,
            ..Default::default()
        });
    }
    if !found.is_empty() {
        *CARDS.lock().unwrap() = found.clone();
    }
    found
}
/// The process of `discover`.
pub fn scan() {
    let backends = if std::env::args().nth(2).as_deref() == Some("dx12") {
        wgpu::Backends::DX12
    } else {
        wgpu::Backends::VULKAN | wgpu::Backends::DX12 | wgpu::Backends::METAL
    };
    let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
        backends,
        ..Default::default()
    });
    let mut cards: Vec<Card> = vec![];
    for adapter in instance.enumerate_adapters(backends) {
        let info = adapter.get_info();
        let card = Card::of(&info);
        // The same card appears once for each engine.
        if info.device_type != wgpu::DeviceType::Cpu && !cards.iter().any(|c| c.same(&card)) {
            cards.push(card);
        }
    }
    println!("{}", serde_json::to_string(&cards).unwrap());
}

#[cfg(test)]
mod tests {
    use super::*;
    fn card(name: &str, vendor: u32, device: u32) -> Card {
        Card {
            name: name.into(),
            vendor,
            device,
        }
    }
    #[test]
    fn only_a_failed_start_is_tried_again() {
        assert!(retry(false, false, Some(FAILED)));
        // Ended by the system, as a driver crash does.
        assert!(retry(false, false, None));
        assert!(!retry(true, false, Some(101)));
        assert!(!retry(false, true, Some(0)));
        assert!(!retry(false, false, Some(OPAQUE)));
    }
    #[test]
    fn both_cards_come_before_the_processor() {
        let cards = [card("Intel", 0x8086, 1), card("NVIDIA", 0x10de, 2)];
        let list = order(None, None, &cards, false, true);
        assert_eq!(list[0], Attempt::default());
        for c in &cards {
            assert!(list.iter().any(|a| a.card.as_ref() == Some(c)));
        }
        assert_eq!(list.last().unwrap().engine, Engine::Processor);
        assert_eq!(
            list.iter()
                .filter(|a| a.engine == Engine::Processor)
                .count(),
            1
        );
        // The first ones are the same before looking for the cards.
        assert_eq!(order(None, None, &[], false, true)[0], list[0]);
    }
    #[test]
    fn the_chosen_card_is_first_and_automatic_follows() {
        let cards = [card("Intel", 0x8086, 1), card("NVIDIA", 0x10de, 2)];
        let list = order(Some(&cards[1]), None, &cards, false, true);
        assert_eq!(list[0].card.as_ref(), Some(&cards[1]));
        assert_eq!(list[1].card.as_ref(), Some(&cards[1]));
        assert!(list.contains(&Attempt::default()));
        let good = Attempt {
            engine: Engine::Dx12,
            card: Some(cards[0].clone()),
        };
        let list = order(None, Some(&good), &cards, false, true);
        assert_eq!(list[0], good);
        assert_eq!(list.iter().filter(|a| **a == good).count(), 1);
    }
    #[test]
    fn transparent_outputs_never_use_directx() {
        let cards = [card("Intel", 0x8086, 1), card("NVIDIA", 0x10de, 2)];
        let list = order(Some(&cards[0]), None, &cards, true, true);
        assert!(
            list.iter()
                .all(|a| !matches!(a.engine, Engine::Dx12 | Engine::Processor))
        );
    }
    #[test]
    fn cards_are_recognized_by_every_engine() {
        let nvidia = card("NVIDIA GeForce GTX 1050", 0x10de, 0x1c81);
        assert!(nvidia.same(&card("NVIDIA GeForce GTX 1050/PCIe/SSE2", 0x10de, 0)));
        assert!(!nvidia.same(&card("Intel", 0x8086, 0x1c81)));
        assert!(!card("Intel", 0, 0).same(&card("AMD", 0, 0)));
    }
}
