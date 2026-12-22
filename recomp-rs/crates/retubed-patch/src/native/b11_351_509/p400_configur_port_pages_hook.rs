use crate::lib_helpers::replace_once;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const TAG: &str = "// PORT (port/REPAIRS.md #400)";
const P: &str = "Footlong/Footlong/VendOS/ConfiguR/ConfiguR.cs";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(s) = tree.get(P) else {
        return Ok((0, "400: Footlong not in this tree".to_string()));
    };
    if s.contains(TAG) {
        return Ok((0, "400: already applied".to_string()));
    }
    let old_cb = "\t\t\t\t\t\t\tLoadTab(_homeCat);\n";
    let new_cb = format!(
        "\t\t\t\t\t\t\tPortRaisePagesRequested(); {TAG}: port-added pages (Recomp), after the game's tabs and rows\n{old_cb}"
    );
    let old_m = "\t\tprivate void CommitChange(string id)\n";
    let new_m = format!(
        "\t\t{TAG}: port-added Configure pages (the PC \"Recomp\" page, kit RecompPage). Not in the Quest build.\n\
\t\tpublic static event Action<ConfiguR> PortPagesRequested; {TAG}\n\
\n\
\t\tpublic FreeVendOSSlider PortFreeSliderPrefab => _freeVendOSSlider; {TAG}\n\
\n\
\t\tpublic FixedVendOSSlider PortFixedSliderPrefab => _fixedVendOSSlider; {TAG}\n\
\n\
\t\tpublic VendOSToggle PortTogglePrefab => _vendOSToggle; {TAG}\n\
\n\
\t\tpublic Button PortSettingButtonPrefab => _settingButton; {TAG}\n\
\n\
\t\tpublic Transform PortInputContainer => _inputContainer; {TAG}\n\
\n\
\t\tpublic Transform PortButtonContainer => _buttonContainer; {TAG}\n\
\n\
\t\tpublic string PortCurrentTab => _currentTab; {TAG}\n\
\n\
\t\tpublic string PortHomeTab => _homeCat; {TAG}\n\
\n\
\t\tpublic bool PortInitialized => _initializationState == InitializationState.Initialized; {TAG}\n\
\n\
\t\tpublic IReadOnlyDictionary<string, Button> PortTabs => _tabs; {TAG}\n\
\n\
\t\tpublic IReadOnlyCollection<GameObject> PortTabRows(string key) {TAG}\n\
\t\t{{\n\
\t\t\treturn _tabInputs.TryGetValue(key, out HashSet<GameObject> rows) ? rows : null;\n\
\t\t}}\n\
\n\
\t\t{TAG}: a tab like Opened() makes for a settings category, appended after the existing ones\n\
\t\tpublic Button PortAddPage(string key, string displayName)\n\
\t\t{{\n\
\t\t\tif (_tabs.TryGetValue(key, out Button existing))\n\
\t\t\t{{\n\
\t\t\t\treturn existing;\n\
\t\t\t}}\n\
\t\t\tButton button = UnityEngine.Object.Instantiate(_tabButton, _buttonContainer);\n\
\t\t\tbutton.transform.SetAsLastSibling();\n\
\t\t\tTMP_Text label = button.transform.GetComponentInChildren<TMP_Text>();\n\
\t\t\tif (label != null)\n\
\t\t\t{{\n\
\t\t\t\tlabel.text = displayName;\n\
\t\t\t}}\n\
\t\t\tbutton.onClick.AddListener(() =>\n\
\t\t\t{{\n\
\t\t\t\tthis.VendOS.NavigateAppState(this, new SettingsAppState(key));\n\
\t\t\t}});\n\
\t\t\t_tabs.Add(key, button);\n\
\t\t\tif (!_tabInputs.ContainsKey(key))\n\
\t\t\t{{\n\
\t\t\t\t_tabInputs.Add(key, new HashSet<GameObject>());\n\
\t\t\t}}\n\
\t\t\treturn button;\n\
\t\t}}\n\
\n\
\t\t{TAG}: a row like DoInitialize makes (same prefab, same container, shown with its tab)\n\
\t\tpublic T PortAddRow<T>(string key, T prefab) where T : Component\n\
\t\t{{\n\
\t\t\tT row = UnityEngine.Object.Instantiate(prefab, _inputContainer);\n\
\t\t\tif (!_tabInputs.TryGetValue(key, out HashSet<GameObject> rows))\n\
\t\t\t{{\n\
\t\t\t\trows = new HashSet<GameObject>();\n\
\t\t\t\t_tabInputs.Add(key, rows);\n\
\t\t\t}}\n\
\t\t\trows.Add(row.gameObject);\n\
\t\t\trow.gameObject.SetActive(key == _currentTab);\n\
\t\t\treturn row;\n\
\t\t}}\n\
\n\
\t\tprivate void PortRaisePagesRequested() {TAG}\n\
\t\t{{\n\
\t\t\tAction<ConfiguR> hook = PortPagesRequested;\n\
\t\t\tif (hook == null)\n\
\t\t\t{{\n\
\t\t\t\treturn;\n\
\t\t\t}}\n\
\t\t\tforeach (Delegate d in hook.GetInvocationList())\n\
\t\t\t{{\n\
\t\t\t\ttry\n\
\t\t\t\t{{\n\
\t\t\t\t\t((Action<ConfiguR>)d)(this);\n\
\t\t\t\t}}\n\
\t\t\t\tcatch (Exception ex)\n\
\t\t\t\t{{\n\
\t\t\t\t\tUnityEngine.Debug.LogException(ex, this);\n\
\t\t\t\t}}\n\
\t\t\t}}\n\
\t\t}}\n\
\n\
{old_m}"
    );
    let s = replace_once(s, old_cb, &new_cb, "400: init callback LoadTab(_homeCat)")?;
    let out = replace_once(&s, old_m, &new_m, "400: CommitChange")?;
    tree.set(P.to_string(), out);
    Ok((
        0,
        "400: ConfiguR raises PortPagesRequested after its own tabs and rows (+ PortAddPage / PortAddRow)".to_string(),
    ))
}
