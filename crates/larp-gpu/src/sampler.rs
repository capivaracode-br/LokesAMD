//! Samplers as the host describes them, from the console's sampler
//! description (`CreateSamplerX`), which names the hardware's sampler
//! fields. (Immediate samplers in shader code come decoded with the
//! translation.)

use windows::Win32::Graphics::Direct3D12::*;

mod ground;

/// The most samples an anisotropic filter of the title's may take, over its own: `LARP_ANISO` (8 or 16), which keeps
/// roads and floors sharp farther off at a flat angle. AMD cards only: NVIDIA's pipelines are kept by the places of
/// the title's own samplers (`crate::pipeline`'s `samplers`), and another sampler would have them compiled at every
/// start; its driver has the same setting. Part of a pipeline's name on disk through its root signature, so a sampler
/// written in a program is raised for the world's opaque materials alone ([`raised_in`]): nearly every program of the
/// title has one, and an RX 7600 compiled 90 a minute of its 89,000 pipelines.
fn wanted() -> Option<u32> {
    static WANTED: std::sync::OnceLock<Option<u32>> = std::sync::OnceLock::new();
    *WANTED.get_or_init(|| {
        let most = asked(std::env::var("LARP_ANISO").ok().as_deref())?;
        let amd = crate::host::host()?.is_amd();
        tracing::info!(most, on = amd, programs = ground::GROUND.len(), "anisotropic filters of 4 samples or more raised in the world's opaque materials (LARP_ANISO; AMD cards)");
        amd.then_some(most)
    })
}

/// `LARP_ANISO`'s value.
fn asked(value: Option<&str>) -> Option<u32> {
    value?.trim().parse().ok().filter(|n| matches!(n, 8 | 16))
}

/// The anisotropy a sampler with this host filter gets for the title's `had`.
pub(crate) fn raised(filter: u32, had: u32) -> u32 {
    raise(filter, had, wanted())
}

/// [`raised`] for a sampler written in the program with this hash (`Shader::hash`).
pub(crate) fn raised_in(program: &str, filter: u32, had: u32) -> u32 {
    if is_ground(program) { raised(filter, had) } else { had }
}

fn is_ground(program: &str) -> bool {
    u64::from_str_radix(program, 16).is_ok_and(|h| ground::GROUND.binary_search(&h).is_ok())
}

/// The title's materials filter with 4 samples and some with 8. Its few filters of 2 and its comparison, minimum and
/// maximum ones serve effects, and stay.
fn raise(filter: u32, had: u32, most: Option<u32>) -> u32 {
    const ANISOTROPIC: u32 = 0x55;
    match most {
        Some(most) if filter == ANISOTROPIC && had >= 4 => had.max(most),
        _ => had,
    }
}

/// The fields both forms share.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Fields {
    /// Point 0, bilinear 1, anisotropic point 2, anisotropic bilinear 3.
    mag: u32,
    min: u32,
    /// None 0, point 1, linear 2.
    mip: u32,
    /// Plain 0, minimum 1, maximum 2.
    mode: u32,
    /// Host address modes.
    address: [u32; 3],
    anisotropy: u32,
    /// Host comparison function.
    compare: u32,
    min_lod: f32,
    max_lod: f32,
    bias: f32,
    border: [f32; 4],
}

impl Fields {
    fn host(&self) -> D3D12_SAMPLER_DESC {
        let linear = |f: u32| u32::from(f == 1 || f == 3);
        let aniso = self.mag >= 2 || self.min >= 2;
        // The console compares when the instruction says so, with the
        // sampler's function; the host needs a comparison sampler for that.
        // A sampler given a real test (less ... greater-or-equal) is one;
        // never, always and none are plain samplers.
        const LESS: u32 = 2;
        const GREATER_EQUAL: u32 = 7;
        let compares = (LESS..=GREATER_EQUAL).contains(&self.compare);
        let reduction = match self.mode {
            1 => 2,
            2 => 3,
            _ => u32::from(compares),
        };
        let filter = if aniso {
            0x55
        } else {
            linear(self.min) << 4 | linear(self.mag) << 2 | u32::from(self.mip == 2)
        };
        D3D12_SAMPLER_DESC {
            Filter: D3D12_FILTER((reduction << 7 | filter) as i32),
            AddressU: D3D12_TEXTURE_ADDRESS_MODE(self.address[0] as i32),
            AddressV: D3D12_TEXTURE_ADDRESS_MODE(self.address[1] as i32),
            AddressW: D3D12_TEXTURE_ADDRESS_MODE(self.address[2] as i32),
            MipLODBias: self.bias,
            MaxAnisotropy: if aniso {
                raised(reduction << 7 | filter, self.anisotropy.clamp(1, 16))
            } else {
                1
            },
            ComparisonFunc: D3D12_COMPARISON_FUNC(self.compare.max(1) as i32),
            BorderColor: self.border,
            MinLOD: self.min_lod,
            // Without a mip filter the console samples mip 0 only.
            MaxLOD: if self.mip == 0 {
                self.min_lod
            } else {
                self.max_lod
            },
        }
    }
}

/// The console's sampler description (27 words): flags, magnification,
/// minification, mip and depth filters, filter mode, three address modes,
/// minimum and maximum LOD, LOD bias, secondary bias, anisotropy, its bias
/// and threshold, comparison, border color, then tuning words.
pub(crate) fn console(words: &[u32; 27]) -> D3D12_SAMPLER_DESC {
    let f = |i: usize| f32::from_bits(words[i]);
    Fields {
        mag: words[1],
        min: words[2],
        mip: words[3],
        mode: words[5],
        address: [words[6], words[7], words[8]],
        min_lod: f(9),
        max_lod: f(10),
        bias: f(11),
        anisotropy: words[13],
        compare: words[16],
        border: [f(17), f(18), f(19), f(20)],
    }
    .host()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ground_is_found_by_hash() {
        assert!(ground::GROUND.is_sorted_by(|a, b| a < b));
        assert!(ground::GROUND.iter().all(|h| is_ground(&format!("{h:016x}"))));
        assert!(!is_ground("0000000000000001") && !is_ground("not a hash"));
    }

    #[test]
    fn only_the_materials_filters_are_raised() {
        assert_eq!([None, Some("16"), Some(" 8 "), Some("4"), Some("on")].map(asked), [None, Some(16), Some(8), None, None]);
        assert_eq!(raise(0x55, 4, Some(16)), 16);
        assert_eq!(raise(0x55, 8, Some(16)), 16);
        assert_eq!(raise(0x55, 16, Some(8)), 16);
        assert_eq!(raise(0x55, 2, Some(16)), 2);
        assert_eq!(raise(0xd5, 4, Some(16)), 4);
        assert_eq!(raise(0x15, 1, Some(16)), 1);
        assert_eq!(raise(0x55, 4, None), 4);
    }
}
