use crate::lib_helpers::replace_method;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{Context, Result};

const TAG: &str = "// REPAIRED (port/REPAIRS.md #140)";
const A: &str = "Sirenix.OdinInspector.Attributes/Sirenix/OdinInspector";
const CVW: &str = r"(?m)^\t\tprotected override void CombineValuesWith\(PropertyGroupAttribute other\)";

fn patch_method(tree: &mut SourceTree, file: &str, rx: &str, text: &str) -> Result<()> {
    let p = format!("{A}/{file}");
    let s = tree
        .get(&p)
        .with_context(|| format!("140: missing {p}"))?
        .to_string();
    let s = replace_method(&s, rx, text)?;
    tree.set(p, s);
    Ok(())
}

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let prefix = format!("{A}/");
    let has_dir = tree.iter().any(|(k, _)| k.starts_with(&prefix))
        || tree
            .root
            .join("Sirenix.OdinInspector.Attributes")
            .join("Sirenix")
            .join("OdinInspector")
            .is_dir();
    if !has_dir {
        return Ok((0, "140: no Sirenix in the tree".to_string()));
    }

    patch_method(
        tree,
        "FoldoutGroupAttribute.cs",
        CVW,
        &format!(
            "\t\tprotected override void CombineValuesWith(PropertyGroupAttribute other) {TAG}\n\
\t\t{{\n\
\t\t\tFoldoutGroupAttribute attr = other as FoldoutGroupAttribute;\n\
\t\t\tif (attr.HasDefinedExpanded)\n\
\t\t\t{{\n\
\t\t\t\tHasDefinedExpanded = true;\n\
\t\t\t\texpanded = attr.expanded;\n\
\t\t\t}}\n\
\t\t\tif (HasDefinedExpanded)\n\
\t\t\t{{\n\
\t\t\t\tattr.HasDefinedExpanded = true;\n\
\t\t\t\tattr.expanded = expanded;\n\
\t\t\t}}\n\
\t\t}}"
        ),
    )?;
    patch_method(
        tree,
        "ToggleGroupAttribute.cs",
        CVW,
        &format!(
            "\t\tprotected override void CombineValuesWith(PropertyGroupAttribute other) {TAG}\n\
\t\t{{\n\
\t\t\tToggleGroupAttribute attr = other as ToggleGroupAttribute;\n\
\t\t\tif (ToggleGroupTitle == null)\n\
\t\t\t{{\n\
\t\t\t\tToggleGroupTitle = attr.ToggleGroupTitle;\n\
\t\t\t}}\n\
\t\t\telse if (attr.ToggleGroupTitle == null)\n\
\t\t\t{{\n\
\t\t\t\tattr.ToggleGroupTitle = ToggleGroupTitle;\n\
\t\t\t}}\n\
\t\t\tCollapseOthersOnExpand = CollapseOthersOnExpand && attr.CollapseOthersOnExpand;\n\
\t\t\tattr.CollapseOthersOnExpand = CollapseOthersOnExpand;\n\
\t\t}}"
        ),
    )?;
    patch_method(
        tree,
        "ResponsiveButtonGroupAttribute.cs",
        CVW,
        &format!(
            "\t\tprotected override void CombineValuesWith(PropertyGroupAttribute other) {TAG}\n\
\t\t{{\n\
\t\t\tResponsiveButtonGroupAttribute attr = other as ResponsiveButtonGroupAttribute;\n\
\t\t\tif (attr == null)\n\
\t\t\t{{\n\
\t\t\t\treturn;\n\
\t\t\t}}\n\
\t\t\tif (attr.DefaultButtonSize != ButtonSizes.Medium)\n\
\t\t\t{{\n\
\t\t\t\tDefaultButtonSize = attr.DefaultButtonSize;\n\
\t\t\t}}\n\
\t\t\telse if (DefaultButtonSize != ButtonSizes.Medium)\n\
\t\t\t{{\n\
\t\t\t\tattr.DefaultButtonSize = DefaultButtonSize;\n\
\t\t\t}}\n\
\t\t\tUniformLayout = UniformLayout || attr.UniformLayout;\n\
\t\t}}"
        ),
    )?;
    patch_method(
        tree,
        "TabGroupAttribute.cs",
        CVW,
        &format!(
            "\t\tprotected override void CombineValuesWith(PropertyGroupAttribute other) {TAG}\n\
\t\t{{\n\
\t\t\tTabGroupAttribute attr = other as TabGroupAttribute;\n\
\t\t\tif (attr.TabId == null)\n\
\t\t\t{{\n\
\t\t\t\treturn;\n\
\t\t\t}}\n\
\t\t\tif (attr.TabLayouting != TabLayouting.MultiRow)\n\
\t\t\t{{\n\
\t\t\t\tTabLayouting = attr.TabLayouting;\n\
\t\t\t}}\n\
\t\t\tUseFixedHeight = UseFixedHeight || attr.UseFixedHeight;\n\
\t\t\tPaddingless = Paddingless || attr.Paddingless;\n\
\t\t\tHideTabGroupIfTabGroupOnlyHasOneTab = HideTabGroupIfTabGroupOnlyHasOneTab || attr.HideTabGroupIfTabGroupOnlyHasOneTab;\n\
\t\t\tfor (int i = 0; i < Tabs.Count; i++)\n\
\t\t\t{{\n\
\t\t\t\tTabGroupAttribute tab = Tabs[i];\n\
\t\t\t\tif (tab.TabId == attr.TabId)\n\
\t\t\t\t{{\n\
\t\t\t\t\tif (tab.TextColor == null)\n\
\t\t\t\t\t{{\n\
\t\t\t\t\t\ttab.TextColor = attr.TextColor;\n\
\t\t\t\t\t}}\n\
\t\t\t\t\tif (tab.Icon == SdfIconType.None)\n\
\t\t\t\t\t{{\n\
\t\t\t\t\t\ttab.Icon = attr.Icon;\n\
\t\t\t\t\t}}\n\
\t\t\t\t\tif (tab.TabName == null)\n\
\t\t\t\t\t{{\n\
\t\t\t\t\t\ttab.TabName = attr.TabName;\n\
\t\t\t\t\t}}\n\
\t\t\t\t\treturn;\n\
\t\t\t\t}}\n\
\t\t\t}}\n\
\t\t\tTabs.Add(attr);\n\
\t\t}}"
        ),
    )?;
    patch_method(
        tree,
        "TitleGroupAttribute.cs",
        CVW,
        &format!(
            "\t\tprotected override void CombineValuesWith(PropertyGroupAttribute other) {TAG}\n\
\t\t{{\n\
\t\t\tTitleGroupAttribute attr = other as TitleGroupAttribute;\n\
\t\t\tif (Subtitle != null)\n\
\t\t\t{{\n\
\t\t\t\tattr.Subtitle = Subtitle;\n\
\t\t\t}}\n\
\t\t\telse\n\
\t\t\t{{\n\
\t\t\t\tSubtitle = attr.Subtitle;\n\
\t\t\t}}\n\
\t\t\tif (Alignment != TitleAlignments.Left)\n\
\t\t\t{{\n\
\t\t\t\tattr.Alignment = Alignment;\n\
\t\t\t}}\n\
\t\t\telse\n\
\t\t\t{{\n\
\t\t\t\tAlignment = attr.Alignment;\n\
\t\t\t}}\n\
\t\t\tif (HorizontalLine)\n\
\t\t\t{{\n\
\t\t\t\tHorizontalLine = attr.HorizontalLine;\n\
\t\t\t}}\n\
\t\t\telse\n\
\t\t\t{{\n\
\t\t\t\tattr.HorizontalLine = false;\n\
\t\t\t}}\n\
\t\t\tif (BoldTitle)\n\
\t\t\t{{\n\
\t\t\t\tBoldTitle = attr.BoldTitle;\n\
\t\t\t}}\n\
\t\t\telse\n\
\t\t\t{{\n\
\t\t\t\tattr.BoldTitle = false;\n\
\t\t\t}}\n\
\t\t\tif (Indent)\n\
\t\t\t{{\n\
\t\t\t\tattr.Indent = true;\n\
\t\t\t}}\n\
\t\t\telse\n\
\t\t\t{{\n\
\t\t\t\tIndent = attr.Indent;\n\
\t\t\t}}\n\
\t\t}}"
        ),
    )?;
    patch_method(
        tree,
        "SelfValidationResultItemExtensions.cs",
        r"public static ref SelfValidationResult\.ResultItem WithFix<T>\(this ref SelfValidationResult\.ResultItem item, string title, Action<T> fix, bool offerInInspector = true\)",
        &format!(
            "\t\tpublic static ref SelfValidationResult.ResultItem WithFix<T>(this ref SelfValidationResult.ResultItem item, string title, Action<T> fix, bool offerInInspector = true) where T : new() {TAG}\n\
\t\t{{\n\
\t\t\titem.Fix = SelfFix.Create<T>(title, fix, offerInInspector);\n\
\t\t\treturn ref item;\n\
\t\t}}"
        ),
    )?;
    patch_method(
        tree,
        "SelfValidationResultItemExtensions.cs",
        r"public unsafe static ref SelfValidationResult\.ResultItem WithFix<T>\(this ref SelfValidationResult\.ResultItem item, Action<T> fix, bool offerInInspector = true\)",
        &format!(
            "\t\tpublic static ref SelfValidationResult.ResultItem WithFix<T>(this ref SelfValidationResult.ResultItem item, Action<T> fix, bool offerInInspector = true) where T : new() {TAG}\n\
\t\t{{\n\
\t\t\titem.Fix = SelfFix.Create<T>(fix, offerInInspector);\n\
\t\t\treturn ref item;\n\
\t\t}}"
        ),
    )?;

    Ok((
        0,
        "140: Sirenix attributes: CombineValuesWith x5, WithFix<T> x2".to_string(),
    ))
}
