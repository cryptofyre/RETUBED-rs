use crate::lib_helpers::{remove_type, replace_method, resolve_required};
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{bail, Context, Result};

const TAG: &str = "REPAIRED (port/REPAIRS.md #025)";
const DIR: &str = "Footlong.Content.System/Footlong/Content/";

const CLM_OLD_ANCHOR: &str =
    "A1:935:4:0:146:92fbf11c763179fd:f42ece6945c00dd287bce30b:f42ece6945c00dd287bce30b";

fn edit<F>(tree: &mut SourceTree, rel: &str, done: &mut i32, f: F) -> Result<()>
where
    F: FnOnce(&str) -> Result<String>,
{
    let path = format!("{DIR}{rel}");
    let s = tree
        .get(&path)
        .with_context(|| format!("025: missing {path}"))?
        .to_string();
    if s.contains(TAG) {
        return Ok(());
    }
    let t = f(&s)?;
    if t == s || !t.contains(TAG) {
        bail!("025: {rel} transform did not apply");
    }
    tree.set(path, t);
    *done += 1;
    Ok(())
}

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let mut done = 0i32;

    edit(tree, "FourCC.cs", &mut done, |s| {
        let s = replace_method(
            s,
            r"public FourCC\(string chars\)",
            r#"		// REPAIRED (port/REPAIRS.md #025): the four bytes are one little-endian uint (was: bytes[0] only)
		public FourCC(string chars)
		{
			if (chars == null)
			{
				throw new ArgumentNullException("chars");
			}
			byte[] bytes = Encoding.ASCII.GetBytes(chars);
			if (bytes.Length != 4)
			{
				throw new ArgumentException("FourCC must be exactly four ASCII characters.", "chars");
			}
			_value = BitConverter.ToUInt32(bytes, 0);
		}"#,
        )?;
        let s = replace_method(
            &s,
            r"public FourCC\(byte\[\] bytes\)",
            r#"		public FourCC(byte[] bytes)
		{
			if (bytes.Length != 4)
			{
				throw new ArgumentException("FourCC must be exactly four bytes", "bytes");
			}
			_value = BitConverter.ToUInt32(bytes, 0);
		}"#,
        )?;
        let s = replace_method(
            &s,
            r"public FourCC\(uint value\)",
            r#"		public FourCC(uint value)
		{
			_value = value;
		}"#,
        )?;
        replace_method(
            &s,
            r"public override string ToString\(\)",
            r#"		public override string ToString()
		{
			byte[] bytes = new byte[4]
			{
				(byte)_value,
				(byte)(_value >> 8),
				(byte)(_value >> 16),
				(byte)(_value >> 24)
			};
			return Encoding.ASCII.GetString(bytes);
		}"#,
        )
    })?;

    edit(tree, "ContentLoadRequestAwaiter_1.cs", &mut done, |s| {
        replace_method(
            s,
            r"public ContentLoadRequestAwaiter\(IContentLoadRequest<T> loadRequest\)",
            r#"		public ContentLoadRequestAwaiter(IContentLoadRequest<T> loadRequest)
		{
			_loadRequest = loadRequest; // REPAIRED (port/REPAIRS.md #025)
		}"#,
        )
    })?;

    edit(tree, "AsyncExtensions.cs", &mut done, |s| {
        replace_method(
            s,
            r"public static ContentLoadRequestAwaiter<T> GetAwaiter<T>\(this IContentLoadRequest<T> loadRequest\)",
            r#"		public static ContentLoadRequestAwaiter<T> GetAwaiter<T>(this IContentLoadRequest<T> loadRequest) where T : UnityEngine.Object
		{
			return new ContentLoadRequestAwaiter<T>(loadRequest); // REPAIRED (port/REPAIRS.md #025)
		}"#,
        )
    })?;

    edit(tree, "PackedFile.cs", &mut done, |s| {
        replace_method(
            s,
            r"public static bool TryGetFileEntries\(string archiveFile, out PackedFileEntry\[\] entries\)",
            r#"		// REPAIRED (port/REPAIRS.md #025): magic check is all of "HDOG" + version 0 (decompiled as `==` joined by `||`);
		// try/catch-rethrow + manual Dispose -> using. Manifest offsets are u32: one container < 4 GiB.
		public static bool TryGetFileEntries(string archiveFile, out PackedFileEntry[] entries)
		{
			using FileStream fileStream = new FileStream(archiveFile, FileMode.Open, FileAccess.Read, FileShare.Read);
			using BinaryReader binaryReader = new BinaryReader(fileStream);
			byte[] header = binaryReader.ReadBytes(5);
			if (header.Length < 5 || header[0] != 72 || header[1] != 68 || header[2] != 79 || header[3] != 71 || header[4] != 0)
			{
				entries = null;
				return false;
			}
			fileStream.Seek(-8L, SeekOrigin.End);
			entries = new PackedFileEntry[binaryReader.ReadUInt32()];
			uint manifestOffset = binaryReader.ReadUInt32();
			fileStream.Seek(manifestOffset, SeekOrigin.Begin);
			for (long i = 0; i < entries.Length; i++)
			{
				uint offset = binaryReader.ReadUInt32();
				uint length = binaryReader.ReadUInt32();
				string fileName = binaryReader.ReadString();
				FourCC fourCC = new FourCC(binaryReader.ReadBytes(4));
				entries[i] = new PackedFileEntry(archiveFile, fileName, fourCC, offset, length);
			}
			return true;
		}"#,
        )
    })?;

    edit(tree, "PackedFileEntry.cs", &mut done, |s| {
        let s = remove_type(
            s,
            "private struct CG_DisposeAsync_d__15 : IAsyncStateMachine",
        )?;
        replace_method(
            &s,
            r"public override ValueTask DisposeAsync\(\)",
            r#"			// REPAIRED (port/REPAIRS.md #025): async state machine re-sugared
			public override async ValueTask DisposeAsync()
			{
				await _fs.DisposeAsync();
				await base.DisposeAsync();
			}"#,
        )
    })?;

    edit(tree, "Utils.cs", &mut done, |s| {
        replace_method(
            s,
            r"public unsafe static T\[\] DereferenceArray<T>\(this ExternalReference<T>\[\] src\)",
            r#"		public static T[] DereferenceArray<T>(this ExternalReference<T>[] src) where T : class, IReferencableAsset
		{
			// REPAIRED (port/REPAIRS.md #025): raw ref walk with a 32-byte stride -> indexed loop
			T[] array = new T[src.Length];
			for (long i = 0; i < src.Length; i++)
			{
				array[i] = src[i].GetAsset();
			}
			return array;
		}"#,
        )
    })?;

    edit(tree, "ExternalReference_1.cs", &mut done, |s| {
        replace_method(
            s,
            r"public static bool TryCreate\(string refId, out ExternalReference<T> extRef\)",
            r#"		public static bool TryCreate(string refId, out ExternalReference<T> extRef)
		{
			// REPAIRED (port/REPAIRS.md #025): shared-generic ctor over object + field copy -> ExternalReference<T>
			string objectPath = null;
			string moduleName = null;
			bool flag = ReferenceUtils.TryParseRef(refId, out moduleName, out objectPath);
			extRef = flag ? new ExternalReference<T>(refId, moduleName, objectPath, null) : default;
			return flag;
		}"#,
        )
    })?;

    edit(tree, "ContentLoadManager.cs", &mut done, |s| {
        let old = resolve_required(s, CLM_OLD_ANCHOR, "DereferenceExternalAsset anchor")?;
        if s.matches(&old).count() != 1 {
            bail!("DereferenceExternalAsset anchor");
        }
        let s = s.replace(
            &old,
            "\t\t\t\t\tif (value is T asset) // REPAIRED (port/REPAIRS.md #025): (T)null on an unconstrained T\n\t\t\t\t\t{\n\t\t\t\t\t\treturn asset;\n\t\t\t\t\t}",
        );
        replace_method(
            &s,
            r"internal static IContentLoadRequest<T> GetInternalAssetAsync<T>\(InternalReference reference, CallerInformation callerInformation\)",
            r#"		// REPAIRED (port/REPAIRS.md #025): GetUninitializedObject + `..ctor` + field-wise CallerInformation copy
		// -> plain constructors (the caller information is passed through unchanged)
		internal static IContentLoadRequest<T> GetInternalAssetAsync<T>(InternalReference reference, CallerInformation callerInformation) where T : UnityEngine.Object
		{
			AssetLoadData value = null;
			if (reference == null || string.IsNullOrEmpty(reference.AssetGuid))
			{
				return new DummyContentLoadRequest<T>(new ObjectHandle<T>(reference, null, callerInformation));
			}
			if (ContentTracing)
			{
				TraceLog("[Content] GetInternalAssetAsync " + reference.AssetGuid);
			}
			ThrowIfNotInitialized();
			if (!AssetsByGuid.TryGetValue(reference.AssetGuid, out value))
			{
				Debug.LogError("[Content] The requested asset '" + reference.AssetGuid + "' was not found.");
				return new DummyContentLoadRequest<T>(null);
			}
			if (!(value.LoadedObject != null))
			{
				return new PackedContentLoadRequest<T>(value, reference, callerInformation);
			}
			T val = CheckAndReferenceInternalAsset<T>(value);
			return new DummyContentLoadRequest<T>(new ObjectHandle<T>(reference, val, callerInformation));
		}"#,
        )
    })?;

    Ok((0, format!("025: {done} files repaired")))
}
