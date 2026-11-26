//! The Sahur framework: table-driven characters, memes, and activities.
//!
//! Adding a new character = add a `Kind` variant + one `CharacterDef` row
//! (+ a sprite blob in `assets/sprites/`). Adding a meme = one `MemeDef` row.
//! Adding an activity = one `Gag` variant + one row in the relevant
//! characters' `gags` lists. No other source changes are needed.

/// Which brainrot character a buddy window hosts. One window per kind,
/// staged in by the rollout (one more every ROLLOUT_SECS).
///
/// The `CHARACTERS` table MUST be in the same order as the enum variants:
/// `kind as usize` indexes both the table and the `SPRITES`/`PICS` arrays.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Sahur, Cappuccina, Tralalero, Bombardillo,
    Patapim, Assassino, Ambalabu, Gusini, Camelo, Vaca, Troppi, Bananini,
}

/// Where a character lands in the staged rollout. `First`/`Second`/`Third`
/// are fixed; `Shuffled` characters are randomized per run.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RolloutSlot {
    First,
    Second,
    Third,
    Shuffled,
}

/// A desktop-goose activity a character can fire from Idle. The mischief
/// timer picks one at random from the character's `gags` list.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Gag {
    StealCursor,
    DragWindow,
    CarryNote,
    ShowPicture,
    Conga,
    ErrorDialog,
    Chase,
    Dash,
    Bombing,
    Confetti,
}

/// One character's full definition. All behavior is read from this table.
pub struct CharacterDef {
    pub kind: Kind,
    /// Window class name (must be unique per kind).
    pub class: &'static str,
    /// Premultiplied-BGRA sprite blob + dimensions (bottom-center at feet).
    pub sprite: (&'static [u8], i32, i32),
    /// Greeting shown on spawn and on double-click.
    pub hello: &'static str,
    /// Lines spoken on a poke.
    pub poke_lines: &'static [&'static str],
    /// (pitch, volume) for the character's step/hit sound.
    pub voice: (f32, f32),
    /// Walk speed in px/s.
    pub walk_speed: f32,
    /// Flies: eases toward cruising altitude with a gentle bob.
    pub flies: bool,
    /// Bombs: drops payloads (Bombing/Confetti gags) instead of goose gags.
    pub bombs: bool,
    /// Rollout slot.
    pub rollout: RolloutSlot,
    /// Three lines written on the carried note.
    pub note_lines: [&'static str; 3],
    /// Activities this character can fire from Idle.
    pub gags: &'static [Gag],
}

/// One meme picture shown in a `SahurPic` window.
pub struct MemeDef {
    pub name: &'static str,
    pub blob: &'static [u8],
    pub w: i32,
    pub h: i32,
}

/// The character table. Order MUST match the `Kind` enum variants.
pub static CHARACTERS: &[CharacterDef] = &[
    CharacterDef {
        kind: Kind::Sahur,
        class: "SahurBuddy",
        sprite: (include_bytes!("../assets/sprites/sahur.rgba"), 69, 160),
        hello: "tung tung tung sahur",
        poke_lines: &["SAHUR!!", "oi!", "tung tung tung", "WHO DARES", "wake up..."],
        voice: (1.0, 1.0),
        walk_speed: 55.0,
        flies: false,
        bombs: false,
        rollout: RolloutSlot::First,
        note_lines: ["tung", "tung", "tung? no. u sleep"],
        gags: &[Gag::StealCursor, Gag::DragWindow, Gag::CarryNote, Gag::ShowPicture, Gag::Conga, Gag::ErrorDialog, Gag::Chase],
    },
    CharacterDef {
        kind: Kind::Cappuccina,
        class: "CappuccinaBuddy",
        sprite: (include_bytes!("../assets/sprites/cappuccina.rgba"), 110, 160),
        hello: "♪ ballerina cappuccina ♪",
        poke_lines: &["pirouette~", "la la la ♪", "espresso!", "watch my spin!", "pas de deux?"],
        voice: (2.4, 0.35),
        walk_speed: 70.0,
        flies: false,
        bombs: false,
        rollout: RolloutSlot::Second,
        note_lines: ["a note:", "dance", "break at 3pm ♪"],
        gags: &[Gag::StealCursor, Gag::DragWindow, Gag::CarryNote, Gag::ShowPicture, Gag::Conga, Gag::ErrorDialog, Gag::Chase],
    },
    CharacterDef {
        kind: Kind::Tralalero,
        class: "TralaleroBuddy",
        sprite: (include_bytes!("../assets/sprites/tralalero.rgba"), 179, 160),
        hello: "tralalero tralala",
        poke_lines: &["tralalero!", "HAI HAI HAI", "*sneaker squeak*", "just vibes", "i am SO fast"],
        voice: (0.55, 0.8),
        walk_speed: 95.0,
        flies: false,
        bombs: false,
        rollout: RolloutSlot::Shuffled,
        note_lines: ["HAI", "go run", "with me"],
        gags: &[Gag::Dash],
    },
    CharacterDef {
        kind: Kind::Bombardillo,
        class: "BombardilloBuddy",
        sprite: (include_bytes!("../assets/sprites/bombardillo.rgba"), 251, 160),
        hello: "bombardiro crocodilo",
        poke_lines: &["BOMBARDILOOO", "codice rosso", "payload armed", "*propeller noise*", "incoming..."],
        voice: (1.6, 0.5),
        walk_speed: 130.0,
        flies: true,
        bombs: true,
        rollout: RolloutSlot::Third,
        note_lines: ["to: desktop", "from: the sky", "boom."],
        gags: &[Gag::Bombing, Gag::Confetti],
    },
    CharacterDef {
        kind: Kind::Patapim,
        class: "PatapimBuddy",
        sprite: (include_bytes!("../assets/sprites/brr_brr_patapim.rgba"), 137, 160),
        hello: "brr brr patapim",
        poke_lines: &["BRR BRR", "leaf me alone", "*monkey noises*", "photosynthesis!", "i AM the forest"],
        voice: (0.8, 0.6),
        walk_speed: 45.0,
        flies: false,
        bombs: false,
        rollout: RolloutSlot::Shuffled,
        note_lines: ["brr", "brr", "water me"],
        gags: &[Gag::StealCursor, Gag::DragWindow, Gag::CarryNote, Gag::ShowPicture, Gag::Conga, Gag::ErrorDialog, Gag::Chase],
    },
    CharacterDef {
        kind: Kind::Assassino,
        class: "AssassinoBuddy",
        sprite: (include_bytes!("../assets/sprites/cappuccino_assassino.rgba"), 118, 160),
        hello: "*sips espresso silently*",
        poke_lines: &["...", "you did not see me", "*katana shing*", "caffeinated.", "nothing personal"],
        voice: (2.8, 0.3),
        walk_speed: 110.0,
        flies: false,
        bombs: false,
        rollout: RolloutSlot::Shuffled,
        note_lines: ["mission:", "accepted", "*vanishes*"],
        gags: &[Gag::StealCursor, Gag::DragWindow, Gag::CarryNote, Gag::ShowPicture, Gag::Conga, Gag::ErrorDialog, Gag::Chase],
    },
    CharacterDef {
        kind: Kind::Ambalabu,
        class: "AmbalabuBuddy",
        sprite: (include_bytes!("../assets/sprites/boneca_ambalabu.rgba"), 95, 160),
        hello: "boneca ambalabu",
        poke_lines: &["ribbit", "vroom vroom", "check my tread", "*tire screech*", "road trip?"],
        voice: (0.9, 0.7),
        walk_speed: 75.0,
        flies: false,
        bombs: false,
        rollout: RolloutSlot::Shuffled,
        note_lines: ["flat tire?", "not today", "vroom"],
        gags: &[Gag::StealCursor, Gag::DragWindow, Gag::CarryNote, Gag::ShowPicture, Gag::Conga, Gag::ErrorDialog, Gag::Chase],
    },
    CharacterDef {
        kind: Kind::Gusini,
        class: "GusiniBuddy",
        sprite: (include_bytes!("../assets/sprites/bombombini_gusini.rgba"), 281, 160),
        hello: "bombombini gusini honk",
        poke_lines: &["HONK", "goose squadron", "payload of eggs", "HONK HONK", "air support has arrived"],
        voice: (2.0, 0.6),
        walk_speed: 140.0,
        flies: true,
        bombs: true,
        rollout: RolloutSlot::Shuffled,
        note_lines: ["HONK", "payload:", "eggs"],
        gags: &[Gag::Bombing, Gag::Confetti],
    },
    CharacterDef {
        kind: Kind::Camelo,
        class: "CameloBuddy",
        sprite: (include_bytes!("../assets/sprites/frigo_camelo.rgba"), 130, 160),
        hello: "frigo camelo brrr",
        poke_lines: &["brrr...", "fresh milk, expired", "desert mode", "i am a fridge camel", "*camel noise*"],
        voice: (0.5, 0.6),
        walk_speed: 60.0,
        flies: false,
        bombs: false,
        rollout: RolloutSlot::Shuffled,
        note_lines: ["fresh:", "nothing", "brrr cold"],
        gags: &[Gag::StealCursor, Gag::DragWindow, Gag::CarryNote, Gag::ShowPicture, Gag::Conga, Gag::ErrorDialog, Gag::Chase],
    },
    CharacterDef {
        kind: Kind::Vaca,
        class: "VacaBuddy",
        sprite: (include_bytes!("../assets/sprites/la_vaca_saturno_saturnita.rgba"), 162, 160),
        hello: "la vaca saturno saturnita",
        poke_lines: &["moo", "saturn says hi", "orbital moo", "ring of destiny", "i orbit therefore i am"],
        voice: (0.4, 0.9),
        walk_speed: 40.0,
        flies: false,
        bombs: false,
        rollout: RolloutSlot::Shuffled,
        note_lines: ["from saturn", "with love", "moo"],
        gags: &[Gag::StealCursor, Gag::DragWindow, Gag::CarryNote, Gag::ShowPicture, Gag::Conga, Gag::ErrorDialog, Gag::Chase],
    },
    CharacterDef {
        kind: Kind::Troppi,
        class: "TroppiBuddy",
        sprite: (include_bytes!("../assets/sprites/trippi_troppi.rgba"), 153, 160),
        hello: "trippi troppi tralala",
        poke_lines: &["trippi!", "scuttle scuttle", "shrimp cat reporting", "let me shrimply pass", "troppi troppi!"],
        voice: (1.9, 0.5),
        walk_speed: 85.0,
        flies: false,
        bombs: false,
        rollout: RolloutSlot::Shuffled,
        note_lines: ["scuttle", "scuttle", "shrimp things"],
        gags: &[Gag::StealCursor, Gag::DragWindow, Gag::CarryNote, Gag::ShowPicture, Gag::Conga, Gag::ErrorDialog, Gag::Chase],
    },
    CharacterDef {
        kind: Kind::Bananini,
        class: "BananiniBuddy",
        sprite: (include_bytes!("../assets/sprites/chimpanzini_bananini.rgba"), 131, 160),
        hello: "chimpanzini bananini",
        poke_lines: &["oo oo aa", "peel carefully", "potassium!", "banana mode", "chimp things"],
        voice: (1.4, 0.6),
        walk_speed: 90.0,
        flies: false,
        bombs: false,
        rollout: RolloutSlot::Shuffled,
        note_lines: ["oo oo", "aa aa", "banana"],
        gags: &[Gag::StealCursor, Gag::DragWindow, Gag::CarryNote, Gag::ShowPicture, Gag::Conga, Gag::ErrorDialog, Gag::Chase],
    },
];

/// The meme table. Order is arbitrary; `spawn_picture` picks at random.
pub static MEMES: &[MemeDef] = &[
    MemeDef { name: "lebron1", blob: include_bytes!("../assets/sprites/meme_lebron1.rgba"), w: 112, h: 140 },
    MemeDef { name: "lebron2", blob: include_bytes!("../assets/sprites/meme_lebron2.rgba"), w: 140, h: 140 },
    MemeDef { name: "lebron3", blob: include_bytes!("../assets/sprites/meme_lebron3.rgba"), w: 216, h: 122 },
    MemeDef { name: "court", blob: include_bytes!("../assets/sprites/meme_court.rgba"), w: 112, h: 140 },
    MemeDef { name: "face", blob: include_bytes!("../assets/sprites/meme_face.rgba"), w: 140, h: 140 },
    MemeDef { name: "pepe", blob: include_bytes!("../assets/sprites/meme_pepe.rgba"), w: 140, h: 140 },
    MemeDef { name: "rock", blob: include_bytes!("../assets/sprites/meme_rock.rgba"), w: 132, h: 140 },
    MemeDef { name: "brain", blob: include_bytes!("../assets/sprites/meme_brain.rgba"), w: 100, h: 140 },
    MemeDef { name: "disaster", blob: include_bytes!("../assets/sprites/meme_disaster.rgba"), w: 145, h: 140 },
    MemeDef { name: "picard", blob: include_bytes!("../assets/sprites/meme_picard.rgba"), w: 216, h: 127 },
    MemeDef { name: "stunned", blob: include_bytes!("../assets/sprites/meme_stunned.rgba"), w: 55, h: 140 },
];

impl Kind {
    /// The full definition for this kind. Indexed by `kind as usize`; the
    /// `CHARACTERS` table order must match the enum variant order.
    pub fn def(self) -> &'static CharacterDef {
        &CHARACTERS[self as usize]
    }

    pub fn sprite(self) -> (&'static [u8], i32, i32) {
        self.def().sprite
    }

    pub fn class(self) -> Vec<u16> {
        wstr(self.def().class)
    }

    pub fn hello(self) -> &'static str {
        self.def().hello
    }

    pub fn poke_lines(self) -> &'static [&'static str] {
        self.def().poke_lines
    }

    pub fn voice(self) -> (f32, f32) {
        self.def().voice
    }

    pub fn walk_speed(self) -> f32 {
        self.def().walk_speed
    }

    pub fn flies(self) -> bool {
        self.def().flies
    }

    pub fn bombs(self) -> bool {
        self.def().bombs
    }

    pub fn gags(self) -> &'static [Gag] {
        self.def().gags
    }

    pub fn note_lines(self) -> [&'static str; 3] {
        self.def().note_lines
    }

    pub fn rollout(self) -> RolloutSlot {
        self.def().rollout
    }
}

/// UTF-16 + nul string, alive across the call.
fn wstr(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}
