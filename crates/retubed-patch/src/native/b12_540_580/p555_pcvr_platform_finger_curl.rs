use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const TAG: &str = "// PORT (port/REPAIRS.md #555)";
const P: &str = "Footlong/Footlong/Platforms/PCVRPlatform.cs";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(orig) = tree.get(P) else {
        return Ok((0, "555: no PCVRPlatform in the tree - nothing to do".to_string()));
    };
    if orig.contains(TAG) {
        return Ok((0, "555: already applied".to_string()));
    }

    let tag_doc = &TAG[3..];
    let old1 = "\t\t\tpublic float gripCurlSmooth;\n\t\t}\n";
    let new1 = format!(
        "\t\t\tpublic float gripCurlSmooth;

\t\t\t{TAG}: the tracked fingers (thumb, index, middle, ring, little) and how far they have taken over
\t\t\tpublic float tracked0, tracked1, tracked2, tracked3, tracked4;

\t\t\tpublic float trackedBlend;
\t\t}}

\t\t/// <summary>{tag_doc}: per-finger curl for the free hand. Fills five values (thumb, index, middle, ring,
\t\t/// little; 0 = the open hand, 1 = the game's ClosedHand pose) and answers true while it has them for that hand.
\t\t/// Null or false: the three-value hand of the Quest build.</summary>
\t\tpublic static Func<Input.XRHand, float[], bool> FingerCurlSource;

\t\tprivate static readonly float[] fingerCurl = new float[5];
"
    );

    let old2 = "\t\t\tHandPose fist = (hand != Input.XRHand.Left) ? FistRight : FistLeft;
\t\t\tfor (int i = 0; i < 26; i++)
\t\t\t{
\t\t\t\tfloat curl;
\t\t\t\tswitch (HandPose.GetFingerFromBone(i))
\t\t\t\t{
\t\t\t\tcase -1:
\t\t\t\t\tcontinue;
\t\t\t\tcase 0:
\t\t\t\t\tcurl = state.thumbTouchSmooth;
\t\t\t\t\tbreak;
\t\t\t\tcase 1:
\t\t\t\t\tcurl = state.indexCurlSmooth;
\t\t\t\t\tbreak;
\t\t\t\tcase 2:
\t\t\t\tcase 3:
\t\t\t\tcase 4:
\t\t\t\t\tcurl = state.gripCurlSmooth;
\t\t\t\t\tbreak;
\t\t\t\tdefault:
\t\t\t\t\tcurl = 0f;
\t\t\t\t\tbreak;
\t\t\t\t}
";
    let new2 = format!(
        "\t\t\t{TAG}: finger tracking, when the kit's source has this hand's fingers
\t\t\tFunc<Input.XRHand, float[], bool> source = FingerCurlSource;
\t\t\tbool tracked = source != null && source(hand, fingerCurl);
\t\t\tif (tracked)
\t\t\t{{
\t\t\t\tbool first = state.trackedBlend <= 0f;   // nothing to smooth from: start at the measured values
\t\t\t\tstate.tracked0 = first ? Mathf.Clamp01(fingerCurl[0]) : Smooth(state.tracked0, Mathf.Clamp01(fingerCurl[0]), 50f);
\t\t\t\tstate.tracked1 = first ? Mathf.Clamp01(fingerCurl[1]) : Smooth(state.tracked1, Mathf.Clamp01(fingerCurl[1]), 50f);
\t\t\t\tstate.tracked2 = first ? Mathf.Clamp01(fingerCurl[2]) : Smooth(state.tracked2, Mathf.Clamp01(fingerCurl[2]), 50f);
\t\t\t\tstate.tracked3 = first ? Mathf.Clamp01(fingerCurl[3]) : Smooth(state.tracked3, Mathf.Clamp01(fingerCurl[3]), 50f);
\t\t\t\tstate.tracked4 = first ? Mathf.Clamp01(fingerCurl[4]) : Smooth(state.tracked4, Mathf.Clamp01(fingerCurl[4]), 50f);
\t\t\t}}
\t\t\tstate.trackedBlend = Mathf.MoveTowards(state.trackedBlend, tracked ? 1f : 0f, HandAnimator.HandDeltaTime * 10f);
\t\t\tHandPose fist = (hand != Input.XRHand.Left) ? FistRight : FistLeft;
\t\t\tfor (int i = 0; i < 26; i++)
\t\t\t{{
\t\t\t\tfloat curl;
\t\t\t\tfloat trackedCurl;
\t\t\t\tswitch (HandPose.GetFingerFromBone(i))
\t\t\t\t{{
\t\t\t\tcase -1:
\t\t\t\t\tcontinue;
\t\t\t\tcase 0:
\t\t\t\t\tcurl = state.thumbTouchSmooth;
\t\t\t\t\ttrackedCurl = state.tracked0;
\t\t\t\t\tbreak;
\t\t\t\tcase 1:
\t\t\t\t\tcurl = state.indexCurlSmooth;
\t\t\t\t\ttrackedCurl = state.tracked1;
\t\t\t\t\tbreak;
\t\t\t\tcase 2:
\t\t\t\t\tcurl = state.gripCurlSmooth;
\t\t\t\t\ttrackedCurl = state.tracked2;
\t\t\t\t\tbreak;
\t\t\t\tcase 3:
\t\t\t\t\tcurl = state.gripCurlSmooth;
\t\t\t\t\ttrackedCurl = state.tracked3;
\t\t\t\t\tbreak;
\t\t\t\tcase 4:
\t\t\t\t\tcurl = state.gripCurlSmooth;
\t\t\t\t\ttrackedCurl = state.tracked4;
\t\t\t\t\tbreak;
\t\t\t\tdefault:
\t\t\t\t\tcurl = 0f;
\t\t\t\t\ttrackedCurl = 0f;
\t\t\t\t\tbreak;
\t\t\t\t}}
\t\t\t\tif (0f < state.trackedBlend)
\t\t\t\t{{
\t\t\t\t\tcurl = Mathf.Lerp(curl, trackedCurl, state.trackedBlend);
\t\t\t\t}}
"
    );

    let s = replace_once(orig, old1, &new1, "555: state fields")?;
    let s = replace_once(&s, old2, &new2, "555: the per-bone curl")?;
    tree.set(P.to_string(), s);
    Ok((
        0,
        "555: PCVRPlatform.FingerCurlSource (per-finger curl of the free hand)".to_string(),
    ))
}
