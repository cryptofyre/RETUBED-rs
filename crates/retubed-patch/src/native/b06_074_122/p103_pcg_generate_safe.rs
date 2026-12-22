use crate::lib_helpers::relift;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const NEW_METHOD: &str = "\
\t\tprivate async Awaitable GenerateSafe(CancellationToken cancelToken)\n\
\t\t{\n\
\t\t\t// REPAIRED (port/REPAIRS.md #103): the try region Rewind did not reconstruct\n\
\t\t\ttry\n\
\t\t\t{\n\
\t\t\t\tawait GenerateAsync(cancelToken);\n\
\t\t\t}\n\
\t\t\tcatch (OperationCanceledException)\n\
\t\t\t{\n\
\t\t\t}\n\
\t\t\tcatch (Exception exception)\n\
\t\t\t{\n\
\t\t\t\tDebug.LogException(exception, this);\n\
\t\t\t}\n\
\t\t}\n";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let (_changed, msg) = relift(
        tree,
        "Footlong/Footlong/PCG/GridLevelGenerator.cs",
        "private struct CG_GenerateSafe_d__62",
        r"\[AsyncStateMachine\(typeof\(CG_GenerateSafe_d__62\)\)\]\s*private Awaitable GenerateSafe\(CancellationToken cancelToken\)",
        NEW_METHOD,
        "103: GridLevelGenerator.GenerateSafe",
    )?;
    Ok((0, msg))
}
