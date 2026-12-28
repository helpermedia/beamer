//! A flat group inside a nested struct: a child of the nested group, with
//! the path of its name behind the field (`osc1/Tuning`). What the group
//! list holds, which groups the parameters are in and what VST3 and AU
//! hosts get.

#![cfg(feature = "derive")]

use beamer::core::parameter_groups::{group_id, GroupInfo, ParameterGroups, ROOT_GROUP_ID};
use beamer::core::parameter_types::{check_unique_ids, ParameterRef};
use beamer::core::types::ParameterId;
use beamer::prelude::*;
use beamer_vst3::vst3::Steinberg::kResultOk;
use beamer_vst3::vst3::Steinberg::Vst::{
    kNoParentUnitId, kRootUnitId, IEditControllerTrait, IUnitInfoTrait, ParameterInfo, ParameterInfo_, UnitInfo,
};
use beamer_vst3::Vst3Processor;

static CONFIG: Config = Config::new("Flat Groups", Category::Instrument, "Bmer", "flgr");

#[beamer::group]
struct EnvelopeGroup {
    #[parameter(id = "attack", name = "Attack", default = 10.0, range = 0.1..=1000.0, kind = "ms")]
    attack: FloatParameter,
}

/// An oscillator whose tuning parameters form a flat group, declared
/// before a parameter of the oscillator's own group and a nested group.
#[beamer::group]
struct OscGroup {
    #[parameter(id = "pitch", name = "Pitch", default = 0, range = -24..=24, group = "Tuning")]
    pitch: IntParameter,

    #[parameter(id = "shape", name = "Shape", default = 0.5, range = 0.0..=1.0)]
    shape: FloatParameter,

    #[parameter(id = "fine", name = "Fine", default = 0.0, range = -1.0..=1.0, group = "Tuning")]
    fine: FloatParameter,

    #[nested(group = "Envelope")]
    envelope: EnvelopeGroup,
}

/// The same oscillator in two fields, next to a flat group of the root.
#[beamer::model]
struct SynthModel {
    #[nested(group = "Osc 1")]
    osc1: OscGroup,

    #[nested(group = "Osc 2")]
    osc2: OscGroup,

    #[parameter(id = "gain", name = "Gain", default = 0.5, range = 0.0..=1.0, group = "Output")]
    gain: FloatParameter,
}

struct Silence;

impl Processor for Silence {
    fn process(&mut self, _buffer: &mut Buffer, _aux: &mut AuxiliaryBuffers, _context: &ProcessContext) {}
}

impl Model for SynthModel {
    type Setup = ();
    type Processor = Silence;

    fn prepare(self: Arc<Self>, _: ()) -> Silence {
        Silence
    }
}

/// The groups after the root, as (id, name, parent id).
fn groups(parameters: &dyn Parameters) -> Vec<(i32, &'static str, i32)> {
    (1..parameters.group_count())
        .filter_map(|index| parameters.group_info(index))
        .map(|group| (group.id, group.name, group.parent_id))
        .collect()
}

#[test]
fn test_flat_group_is_a_child_of_its_nested_group() {
    let model = SynthModel::default();

    // A flat group where its first parameter is, a nested group at its
    // field with the groups inside it right after it.
    assert_eq!(
        groups(&model),
        [
            (group_id("osc1"), "Osc 1", ROOT_GROUP_ID),
            (group_id("osc1/Tuning"), "Tuning", group_id("osc1")),
            (group_id("osc1/envelope"), "Envelope", group_id("osc1")),
            (group_id("osc2"), "Osc 2", ROOT_GROUP_ID),
            (group_id("osc2/Tuning"), "Tuning", group_id("osc2")),
            (group_id("osc2/envelope"), "Envelope", group_id("osc2")),
            (group_id("Output"), "Output", ROOT_GROUP_ID),
        ]
    );

    // Each parameter is in its flat group, or in the group of its struct.
    assert_eq!(model.osc1.pitch.info().group_id, group_id("osc1/Tuning"));
    assert_eq!(model.osc1.fine.info().group_id, group_id("osc1/Tuning"));
    assert_eq!(model.osc1.shape.info().group_id, group_id("osc1"));
    assert_eq!(model.osc2.pitch.info().group_id, group_id("osc2/Tuning"));
    assert_eq!(model.osc2.envelope.attack.info().group_id, group_id("osc2/envelope"));
    assert_eq!(model.gain.info().group_id, group_id("Output"));
    assert!(check_unique_ids(&model).is_ok());
}

#[test]
fn test_nested_group_alone_has_its_flat_group_at_the_root() {
    // A group struct on its own sees itself as the root, as its
    // `ParameterGroups` does.
    let osc = OscGroup::default();
    assert_eq!(
        groups(&osc),
        [
            (group_id("Tuning"), "Tuning", ROOT_GROUP_ID),
            (group_id("envelope"), "Envelope", ROOT_GROUP_ID),
        ]
    );
    assert_eq!(osc.pitch.info().group_id, group_id("Tuning"));
    assert_eq!(osc.shape.info().group_id, ROOT_GROUP_ID);
}

/// A model with a flat group, nested in another model.
#[beamer::model]
struct FilterModel {
    #[parameter(id = "cutoff", name = "Cutoff", default = 0.5, range = 0.0..=1.0, group = "Filter")]
    cutoff: FloatParameter,

    #[parameter(id = "drive", name = "Drive", default = 0.0, range = 0.0..=1.0)]
    drive: FloatParameter,
}

#[beamer::model]
struct ChannelModel {
    #[nested(group = "Channel")]
    channel: FilterModel,
}

#[test]
fn test_flat_group_of_a_model_nested_in_a_model() {
    let model = ChannelModel::default();
    assert_eq!(
        groups(&model),
        [
            (group_id("channel"), "Channel", ROOT_GROUP_ID),
            (group_id("channel/Filter"), "Filter", group_id("channel")),
        ]
    );
    assert_eq!(model.channel.cutoff.info().group_id, group_id("channel/Filter"));
    assert_eq!(model.channel.drive.info().group_id, group_id("channel"));
    // The constant of the inner model holds where it is the root.
    assert_eq!(FilterModel::PARAMETER_GROUP_FILTER, group_id("Filter"));
    assert!(check_unique_ids(&model).is_ok());
}

/// The text of a VST3 string.
fn text(chars: &[u16]) -> String {
    let units: Vec<u16> = chars.iter().take_while(|&&c| c != 0).copied().collect();
    String::from_utf16_lossy(&units)
}

#[test]
fn test_vst3_flat_group_is_a_unit_inside_its_nested_group() {
    let processor = Vst3Processor::<SynthModel>::new(&CONFIG);

    // SAFETY: the processor lives for the whole block; `info` is a
    // writable local the call fills in.
    let units: Vec<(i32, i32, String)> = unsafe {
        (0..processor.getUnitCount())
            .map(|index| {
                let mut info: UnitInfo = std::mem::zeroed();
                assert_eq!(processor.getUnitInfo(index, &mut info), kResultOk);
                (info.id, info.parentUnitId, text(&info.name))
            })
            .collect()
    };
    let expected = [
        (kRootUnitId, kNoParentUnitId, "Root"),
        (1, kRootUnitId, "Osc 1"),
        (2, 1, "Tuning"),
        (3, 1, "Envelope"),
        (4, kRootUnitId, "Osc 2"),
        (5, 4, "Tuning"),
        (6, 4, "Envelope"),
        (7, kRootUnitId, "Output"),
    ];
    let expected: Vec<(i32, i32, String)> =
        expected.iter().map(|&(id, parent, name)| (id, parent, name.to_string())).collect();
    assert_eq!(units, expected);

    // SAFETY: as above.
    let parameters: Vec<(String, i32)> = unsafe {
        (0..processor.getParameterCount())
            .map(|index| {
                let mut info: ParameterInfo = std::mem::zeroed();
                assert_eq!(processor.getParameterInfo(index, &mut info), kResultOk);
                info
            })
            // The parameters for MIDI controllers are hidden.
            .filter(|info| info.flags & ParameterInfo_::ParameterFlags_::kIsHidden == 0)
            .map(|info| (text(&info.title), info.unitId))
            .collect()
    };
    // A flat group's parameters come together where its first one is.
    let expected = [
        ("Pitch", 2),
        ("Fine", 2),
        ("Shape", 1),
        ("Attack", 3),
        ("Pitch", 5),
        ("Fine", 5),
        ("Shape", 4),
        ("Attack", 6),
        ("Gain", 7),
    ];
    let expected: Vec<(String, i32)> = expected.iter().map(|&(name, unit)| (name.to_string(), unit)).collect();
    assert_eq!(parameters, expected);
}

#[cfg(target_os = "macos")]
#[test]
fn test_au_lists_the_flat_group_under_its_nested_group() {
    use std::ffi::CStr;

    use beamer_au::bridge::{
        beamer_au_create_instance, beamer_au_destroy_instance, beamer_au_get_group_count,
        beamer_au_get_group_info, beamer_au_get_parameter_count, beamer_au_get_parameter_info,
        BeamerAuGroupInfo, BeamerAuParameterInfo,
    };
    use beamer_au::factory::register_factory;
    use beamer_au::{AuPluginInstance, AuProcessor};

    fn create() -> Box<dyn AuPluginInstance> {
        Box::new(AuProcessor::<SynthModel>::new())
    }

    // One plugin per process: this test is the only one that registers.
    register_factory(create, &CONFIG);
    let instance = beamer_au_create_instance();
    assert!(!instance.is_null());

    // The AU wrappers build their groups and clumps from this list, the
    // root first; they name a group inside a group by the path of the
    // names ("Osc 1 / Tuning").
    let groups: Vec<(i32, String, i32)> = (0..beamer_au_get_group_count(instance))
        .map(|index| {
            let mut group = BeamerAuGroupInfo::default();
            assert!(beamer_au_get_group_info(instance, index, &mut group));
            // SAFETY: The bridge terminates the name.
            let name = unsafe { CStr::from_ptr(group.name.as_ptr()) }.to_string_lossy().into_owned();
            (group.id, name, group.parent_id)
        })
        .collect();
    assert_eq!(groups[0], (ROOT_GROUP_ID, String::new(), ROOT_GROUP_ID));
    assert_eq!(groups[2], (group_id("osc1/Tuning"), "Tuning".to_string(), group_id("osc1")));
    assert_eq!(groups[5], (group_id("osc2/Tuning"), "Tuning".to_string(), group_id("osc2")));
    assert_eq!(groups.len(), 8);

    let pitch_groups: Vec<i32> = (0..beamer_au_get_parameter_count(instance))
        .filter_map(|index| {
            let mut info = BeamerAuParameterInfo::default();
            assert!(beamer_au_get_parameter_info(instance, index, &mut info));
            // SAFETY: The bridge terminates the name.
            let name = unsafe { CStr::from_ptr(info.name.as_ptr()) }.to_string_lossy().into_owned();
            (name == "Pitch").then_some(info.group_id)
        })
        .collect();
    assert_eq!(pitch_groups, [group_id("osc1/Tuning"), group_id("osc2/Tuning")]);

    beamer_au_destroy_instance(instance);
}

/// The oscillator one level deeper, in a field that is a keyword.
#[beamer::group]
struct VoiceGroup {
    #[nested(group = "Osc")]
    r#type: OscGroup,
}

#[beamer::model]
struct VoiceModel {
    #[nested(group = "Voice")]
    voice: VoiceGroup,
}

#[test]
fn test_flat_group_two_levels_down_has_the_whole_path() {
    let model = VoiceModel::default();
    assert_eq!(
        groups(&model),
        [
            (group_id("voice"), "Voice", ROOT_GROUP_ID),
            (group_id("voice/type"), "Osc", group_id("voice")),
            (group_id("voice/type/Tuning"), "Tuning", group_id("voice/type")),
            (group_id("voice/type/envelope"), "Envelope", group_id("voice/type")),
        ]
    );
    assert_eq!(model.voice.r#type.pitch.info().group_id, group_id("voice/type/Tuning"));
    assert_eq!(model.voice.r#type.shape.info().group_id, group_id("voice/type"));
    assert!(check_unique_ids(&model).is_ok());
}

/// A group that writes its own `Default`, with a flat group.
#[beamer::group(no_default)]
struct HandMadeGroup {
    #[parameter(id = "rate", group = "Motion")]
    rate: FloatParameter,

    #[parameter(id = "depth")]
    depth: FloatParameter,
}

impl Default for HandMadeGroup {
    fn default() -> Self {
        let mut group = Self {
            rate: FloatParameter::new("Rate", 1.0, 0.1..=10.0),
            depth: FloatParameter::new("Depth", 0.5, 0.0..=1.0),
        };
        // What the generated `Default` does after building the value.
        group.assign_ids("");
        group.set_group_ids();
        group
    }
}

#[beamer::model]
struct HandMadeModel {
    #[nested(group = "LFO")]
    lfo: HandMadeGroup,
}

/// A model whose hand-written `Default` gives the ids but forgets the
/// groups: its oscillator keeps the groups it has on its own.
#[beamer::model(no_default)]
struct ForgetfulModel {
    #[nested(group = "Osc 1")]
    osc1: OscGroup,
}

impl Default for ForgetfulModel {
    fn default() -> Self {
        let mut model = Self { osc1: OscGroup::default() };
        model.assign_ids("");
        model
    }
}

#[test]
fn test_hand_written_defaults() {
    // The parent gives the hand-made group's flat group its path.
    let model = HandMadeModel::default();
    assert_eq!(model.lfo.rate.info().group_id, group_id("lfo/Motion"));
    assert_eq!(model.lfo.depth.info().group_id, group_id("lfo"));
    assert!(check_unique_ids(&model).is_ok());

    // Without `set_group_ids()` the pitch stays in "Tuning" of the
    // oscillator alone, which the model does not list.
    let error = check_unique_ids(&ForgetfulModel::default()).expect_err("the groups were never set");
    assert!(error.contains("\"osc1/pitch\""), "{error}");
    assert!(error.contains("set_group_ids()"), "{error}");
}

/// A root that implements `Parameters` by hand on the trait's defaults
/// and nests the oscillator. Its own parameter keeps the group it was
/// built with.
struct HandWrittenRoot {
    level: FloatParameter,
    osc: OscGroup,
}

impl HandWrittenRoot {
    fn new() -> Self {
        let mut root = Self {
            level: FloatParameter::new("Level", 0.5, 0.0..=1.0).with_string_id("level").with_group(group_id("level")),
            osc: OscGroup::default(),
        };
        root.osc.assign_ids("osc");
        root.assign_group_ids("", ROOT_GROUP_ID);
        root
    }

    /// The root, its own group, then the nested groups.
    fn groups(&self) -> Vec<GroupInfo> {
        let mut groups = vec![GroupInfo::root(), GroupInfo::new(group_id("level"), "Level", ROOT_GROUP_ID)];
        self.collect_groups(&mut groups, "", ROOT_GROUP_ID);
        groups
    }
}

impl ParameterGroups for HandWrittenRoot {
    fn group_count(&self) -> usize {
        self.groups().len()
    }

    fn group_info(&self, index: usize) -> Option<GroupInfo> {
        self.groups().get(index).cloned()
    }
}

impl Parameters for HandWrittenRoot {
    fn count(&self) -> usize {
        1 + Parameters::count(&self.osc)
    }

    fn iter(&self) -> Box<dyn Iterator<Item = &dyn ParameterRef> + '_> {
        Box::new(std::iter::once(&self.level as &dyn ParameterRef).chain(Parameters::iter(&self.osc)))
    }

    fn by_id(&self, id: ParameterId) -> Option<&dyn ParameterRef> {
        self.iter().find(|parameter| parameter.id() == id)
    }

    fn nested_count(&self) -> usize {
        1
    }

    fn nested_group(&self, index: usize) -> Option<(&'static str, &'static str, &dyn Parameters)> {
        (index == 0).then_some(("osc", "Osc", &self.osc as &dyn Parameters))
    }

    fn nested_group_mut(&mut self, index: usize) -> Option<(&'static str, &'static str, &mut dyn Parameters)> {
        (index == 0).then_some(("osc", "Osc", &mut self.osc as &mut dyn Parameters))
    }
}

#[test]
fn test_trait_defaults_reach_the_flat_groups_of_a_nested_struct() {
    let root = HandWrittenRoot::new();
    assert_eq!(root.level.info().group_id, group_id("level"));
    assert_eq!(root.osc.pitch.info().group_id, group_id("osc/Tuning"));
    assert_eq!(root.osc.shape.info().group_id, group_id("osc"));
    assert_eq!(
        groups(&root),
        [
            (group_id("level"), "Level", ROOT_GROUP_ID),
            (group_id("osc"), "Osc", ROOT_GROUP_ID),
            (group_id("osc/Tuning"), "Tuning", group_id("osc")),
            (group_id("osc/envelope"), "Envelope", group_id("osc")),
        ]
    );
    assert!(check_unique_ids(&root).is_ok());
}

/// Two flat groups inside nested ones that a hand-written list gives one
/// id, as a clash of their hashes would.
struct ClashingGroups;

impl ParameterGroups for ClashingGroups {
    fn group_count(&self) -> usize {
        5
    }

    fn group_info(&self, index: usize) -> Option<GroupInfo> {
        [
            GroupInfo::root(),
            GroupInfo::new(10, "Osc 1", ROOT_GROUP_ID),
            GroupInfo::new(11, "Tuning", 10),
            GroupInfo::new(12, "Osc 2", ROOT_GROUP_ID),
            GroupInfo::new(11, "Tuning", 12),
        ]
        .get(index)
        .cloned()
    }
}

impl Parameters for ClashingGroups {
    fn count(&self) -> usize {
        0
    }

    fn iter(&self) -> Box<dyn Iterator<Item = &dyn ParameterRef> + '_> {
        Box::new(std::iter::empty())
    }

    fn by_id(&self, _id: ParameterId) -> Option<&dyn ParameterRef> {
        None
    }
}

#[test]
fn test_clash_names_the_group_a_flat_group_sits_in() {
    let error = check_unique_ids(&ClashingGroups).expect_err("two groups with one id");
    assert!(error.contains("\"Tuning\" (in \"Osc 1\")"), "{error}");
    assert!(error.contains("\"Tuning\" (in \"Osc 2\")"), "{error}");
}
