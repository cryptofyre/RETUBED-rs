use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Result};
use regex::Regex;
use std::sync::LazyLock;

const TAG: &str = "// REPAIRED (port/REPAIRS.md #222)";
const PR: &str = "Footlong/Footlong/PortCompat/PortResources.cs";

static SHADER_FIND_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?m)^([^\n]*?)\bShader\.Find\(("[^"\n]*")\)([^\n]*)$"#).unwrap());

pub fn run(tree: &mut SourceTree, _ctx: &NativeCtx<'_>) -> Result<(i32, String)> {
    let Some(orig) = tree.get(PR) else {
        return Ok((0, "222: PortResources (#101) not in the tree".to_string()));
    };
    if orig.contains("FindShader") {
        return Ok((0, "222: already applied".to_string()));
    }
    let mut s = orig.to_string();

    let old_using = "using System.IO;\n";
    if s.matches(old_using).count() != 1 {
        bail!("222: PortResources usings not as expected");
    }
    s = s.replace(
        old_using,
        &format!("using System.Collections.Generic; {TAG}\nusing System.IO;\n"),
    );

    let anchor = "\t\tpublic static UnityEngine.Object Load(string path)\n\
                  \t\t{\n\
                  \t\t\treturn Load(path, typeof(UnityEngine.Object));\n\
                  \t\t}\n";
    if s.matches(anchor).count() != 1 {
        bail!("222: PortResources.Load(string) not found");
    }
    let method = format!(
        "{anchor}\n\
         \t\t{TAG}: Shader.Find, falling back to the built-in Resources bundle's shader of that name (the Quest\n\
         \t\t// player's ScriptMapper resolves its \"Hidden/...\" blit shaders from its Resources; our PC player has none of them).\n\
         \t\tprivate static Dictionary<string, Shader> _bundleShaders;\n\
         \n\
         \t\tpublic static Shader FindShader(string name)\n\
         \t\t{{\n\
         \t\t\tShader found = Shader.Find(name);\n\
         \t\t\tif (found != null)\n\
         \t\t\t{{\n\
         \t\t\t\treturn found;\n\
         \t\t\t}}\n\
         \t\t\tAssetBundle bundle = Bundle;\n\
         \t\t\tif (bundle == null)\n\
         \t\t\t{{\n\
         \t\t\t\treturn null;\n\
         \t\t\t}}\n\
         \t\t\tif (_bundleShaders == null)\n\
         \t\t\t{{\n\
         \t\t\t\t_bundleShaders = new Dictionary<string, Shader>();\n\
         \t\t\t\tforeach (Shader shader in bundle.LoadAllAssets<Shader>())\n\
         \t\t\t\t{{\n\
         \t\t\t\t\tif (shader != null && !_bundleShaders.ContainsKey(shader.name))\n\
         \t\t\t\t\t{{\n\
         \t\t\t\t\t\t_bundleShaders.Add(shader.name, shader);\n\
         \t\t\t\t\t}}\n\
         \t\t\t\t}}\n\
         \t\t\t}}\n\
         \t\t\t_bundleShaders.TryGetValue(name, out Shader fromBundle);\n\
         \t\t\tif (fromBundle == null)\n\
         \t\t\t{{\n\
         \t\t\t\tDebug.LogWarning(\"[PortResources] shader '\" + name + \"' is neither in the player nor in \" + BundleFile);\n\
         \t\t\t}}\n\
         \t\t\treturn fromBundle;\n\
         \t\t}}\n"
    );
    s = s.replace(anchor, &method);
    tree.set(PR.to_string(), s);

    let mut n = 0usize;
    for rel in tree.assembly_paths("Footlong") {
        if rel.rsplit('/').next() == Some("PortResources.cs") {
            continue;
        }
        let t = tree.get(&rel).unwrap().to_string();
        if !t.contains("Shader.Find(") {
            continue;
        }
        let mut k = 0usize;
        let t2 = SHADER_FIND_RE
            .replace_all(&t, |m: &regex::Captures| {
                k += 1;
                format!(
                    "{}global::Footlong.PortCompat.PortResources.FindShader({}){} {TAG}",
                    &m[1], &m[2], &m[3]
                )
            })
            .into_owned();
        if k > 0 {
            tree.set(rel, t2);
            n += k;
        }
    }
    if n < 7 {
        bail!("222: only {n} Shader.Find sites (expected the 4 SosigDamageRenderer ones and more)");
    }

    Ok((0, format!("222: PortResources.FindShader + {n} Shader.Find sites")))
}
