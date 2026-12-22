#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InputMethod {
    /// Standard Telex, including standalone `w` → `ư`.
    #[default]
    Telex,
    /// Telex that keeps a standalone `w` literal.
    SimpleTelex,
    /// VNI commands supplied as logical ASCII digits.
    Vni,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TonePlacement {
    #[default]
    Traditional,
    Modern,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EngineConfig {
    pub input_method: InputMethod,
    pub tone_placement: TonePlacement,
}
