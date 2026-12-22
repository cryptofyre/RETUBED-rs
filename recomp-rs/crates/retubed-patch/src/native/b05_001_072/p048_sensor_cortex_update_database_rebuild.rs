use crate::lib_helpers::replace_method_anchored;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{Context, Result};

const REL: &str = "FootlongAI/Footlong/AI/SensorCortex.cs";
const MARK: &str = "REBUILT BY HAND (port/REPAIRS.md #048)";
const ANCHOR: &str =
    "A1:66:1:2:87:dc30a30ea5437b1d:dc30a30ea5437b1de68de15b:d61c315c350f50f29b9295ab";

const NEW_METHOD: &str = r#"		internal void UpdateDatabase(NativeArray<Observation> sensorObs, double curTime)
		{
			// REBUILT BY HAND (port/REPAIRS.md #048)
			for (int i = 0; i < sensorObs.Length; i++)
			{
				Observation obs = sensorObs[i];
				if (!(obs.Occlusion <= 0f))
				{
					if (!_database.TryGetValue(obs.Entity, out UnsafeList<Observation> list))
					{
						list = new UnsafeList<Observation>(16, Allocator.Persistent);
					}
					list.Add(in obs);
					_database[obs.Entity] = list;
				}
			}
			NativeList<Entity> forgotten = new NativeList<Entity>(4, Allocator.Temp);
			UnsafeHashMap<Entity, UnsafeList<Observation>>.Enumerator entries = _database.GetEnumerator();
			while (entries.MoveNext())
			{
				KVPair<Entity, UnsafeList<Observation>> entry = entries.Current;
				UnsafeList<Observation> list = entry.Value;
				for (int i = list.Length - 1; i >= 0; i--)
				{
					if ((double)MaxMemoryTime <= curTime - list[i].Time)
					{
						list.RemoveRange(0, i + 1);
						break;
					}
				}
				if (list.Length != 0)
				{
					_database[entry.Key] = list;
				}
				else
				{
					list.Dispose();
					forgotten.Add(entry.Key);
				}
			}
			for (int i = 0; i < forgotten.Length; i++)
			{
				_database.Remove(forgotten[i]);
			}
			forgotten.Dispose();
			int count = _database.Count;
			int maxObjects = MaxObjects;
			int excess = count - maxObjects;
			if (count <= maxObjects)
			{
				return;
			}
			NativeArray<(Entity, double)> oldest = new NativeArray<(Entity, double)>(excess, Allocator.Temp);
			int filled = 0;
			entries = _database.GetEnumerator();
			while (entries.MoveNext())
			{
				KVPair<Entity, UnsafeList<Observation>> entry = entries.Current;
				UnsafeList<Observation> list = entry.Value;
				double time = list[list.Length - 1].Time;
				int slot;
				if (filled >= excess)
				{
					if (!(time < oldest[excess - 1].Item2))
					{
						continue;
					}
					slot = excess - 1;
				}
				else
				{
					slot = filled;
				}
				while (slot >= 1 && time < oldest[slot - 1].Item2)
				{
					oldest[slot] = oldest[slot - 1];
					slot--;
				}
				oldest[slot] = (entry.Key, time);
				filled++;
			}
			for (int i = 0; i < excess; i++)
			{
				Entity key = oldest[i].Item1;
				if (_database.TryGetValue(key, out UnsafeList<Observation> list))
				{
					list.Dispose();
				}
				_database.Remove(key);
			}
			oldest.Dispose();
		}"#;

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let s = tree
        .get(REL)
        .with_context(|| format!("048: missing {REL}"))?
        .to_string();
    if s.contains(MARK) {
        return Ok((0, "048: already applied".into()));
    }
    let s = replace_method_anchored(&s, ANCHOR, NEW_METHOD, "048 SensorCortex.UpdateDatabase")?;
    tree.set(REL, s);
    Ok((0, "048: SensorCortex.UpdateDatabase rebuilt".into()))
}
