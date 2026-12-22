use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};

const TAG: &str = "// REPAIRED (port/REPAIRS.md #183)";
const ASM: &str = "BrewedInk.MarkdownSupport";
const D: &str = "BrewedInk.MarkdownSupport/BrewedInk/MarkdownSupport/";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.has_assembly(ASM) {
        return Ok((0, "183: no BrewedInk.MarkdownSupport in the tree".into()));
    }
    let tex_rel = format!("{D}UMarkdownTextureLoaders.cs");
    if tree
        .get(&tex_rel)
        .ok_or_else(|| anyhow::anyhow!("183: missing file {tex_rel}"))?
        .contains(TAG)
    {
        return Ok((0, "183: already applied".into()));
    }

    let file_edits: Vec<(String, Vec<(&str, String)>)> = vec![
        (
            format!("{D}MarkdownVisualElement.cs"),
            vec![(
                "\t\t\t__Rewind.Note(\"8 part(s) of this method were not recovered: Rgctx value used as data (%42 Load); Rgctx value used as data (%331 Load); Rgctx value used as data (%472 Load); load: address without a typed base\");\n\
\t\t\tlong bits = 1L; // REPAIRED (port/REPAIRS.md #052): object handle\n\
\t\t\tCG__c__DisplayClass1_0<T> bits__obj = new CG__c__DisplayClass1_0<T>();\n\
\t\t\t__Rewind.Effect(\"__store8((t3 + 16L), value)\");\n",
                format!(
                    "\t\t\tCG__c__DisplayClass1_0<T> bits__obj = new CG__c__DisplayClass1_0<T>();\n\
\t\t\tbits__obj.value = value; {TAG}: the closure's store (+16 = its field `value`)\n"
                ),
            )],
        ),
        (
            format!("{D}QueryBuilderExtensions.cs"),
            vec![(
                "\t\t\t__Rewind.Note(\"7 part(s) of this method were not recovered: Rgctx value used as data (%42 Load); Rgctx value used as data (%192 Load); load: address without a typed base; runtime helper ObjectNew not translated\");\n\
\t\t\tlong bits = 1L; // REPAIRED (port/REPAIRS.md #052): object handle\n\
\t\t\tCG__c__DisplayClass0_0<T> bits__obj = new CG__c__DisplayClass0_0<T>();\n\
\t\t\t__Rewind.Effect(\"__store8((t2 + 16L), attributeName)\");\n\
\t\t\t__Rewind.Effect(\"__store8((t2 + 24L), attributePredicate)\");\n",
                format!(
                    "\t\t\tCG__c__DisplayClass0_0<T> bits__obj = new CG__c__DisplayClass0_0<T>();\n\
\t\t\tbits__obj.attributeName = attributeName; {TAG}: the closure's stores (+16, +24 = its two fields)\n\
\t\t\tbits__obj.attributePredicate = attributePredicate; {TAG}\n"
                ),
            )],
        ),
        (
            format!("{D}UMarkdownConverter.cs"),
            vec![
                (
                    "\t\t\t__Rewind.Note(\"1 part(s) of this method were not recovered: Klass value used as data (%6575 SlotValue)\");\n",
                    String::new(),
                ),
                (
                    "VisualElement visualElement5 = Convert(__Rewind.Opaque<UMarkdownContext>(\"__klass()\"), (ThematicBreakBlock)null);",
                    format!(
                        "VisualElement visualElement5 = Convert(context, (ThematicBreakBlock)block); {TAG}: the callee (0x4A89758) reads neither argument"
                    ),
                ),
                (
                    "\t\t\t__Rewind.Note(\"3 part(s) of this method were not recovered: load: no field at offset 0x48 of Markdig.Syntax.Inlines.Inline; address computation: no field at offset 0x48 of Markdig.Syntax.Inlines.Inline; a reference used as a number\");\n",
                    String::new(),
                ),
                (
                    "inline2 = __Rewind.Opaque<Inline>(\"__load8(__address(__reference_arithmetic((m0 + 72L))))\");",
                    format!(
                        "inline2 = ((ContainerInline)inline2).FirstChild; {TAG}: field 0x48 = ContainerInline.FirstChild"
                    ),
                ),
            ],
        ),
        (
            tex_rel,
            vec![(
                "\t\t\tLoadFromEditorAssets(ctx, linkUri, applier);\n\
\t\t\t__Rewind.Effect(\"__unreachable()\");\n",
                format!(
                    "\t\t\tLoadFromEditorAssets(ctx, linkUri, applier); {TAG}: it always throws; Rewind's __unreachable() after it dropped\n"
                ),
            )],
        ),
    ];

    let mut total_edits = 0i32;
    let nfiles = file_edits.len();
    for (rel, edits) in file_edits {
        let mut s = tree
            .get(&rel)
            .ok_or_else(|| anyhow::anyhow!("183: missing file {rel}"))?
            .to_string();
        for (old, new_text) in edits {
            let cnt = s.matches(old).count();
            if cnt != 1 {
                let preview: String = old.chars().take(70).collect();
                bail!("183: {rel}: expected text x{cnt}: {preview:?}");
            }
            s = s.replace(old, &new_text);
            total_edits += 1;
        }
        tree.set(rel, s);
    }

    Ok((0,
        format!("183: BrewedInk.MarkdownSupport: {total_edits} edits in {nfiles} files"),
    ))
}
