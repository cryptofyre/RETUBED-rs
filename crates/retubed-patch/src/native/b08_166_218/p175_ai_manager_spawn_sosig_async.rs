use crate::lib_helpers::relift;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::Result;

const P: &str = "Footlong/Footlong/AIManager.cs";

const NEW: &str = "\t\tpublic async Awaitable<Sosig> SpawnSosigAsync(SosigProfile profile, Vector3 position, Quaternion rotation, Team team, bool noLoot, int seed, Action<Sosig> onSpawned)
\t\t{
\t\t\t// REPAIRED (port/REPAIRS.md #175): re-lifted from CG_SpawnSosigAsync_d__38 (MoveNext 0x4CF6164); the three item spawns' rotation is Quaternion.identity
\t\t\tif (profile == null)
\t\t\t{
\t\t\t\tthrow new ArgumentNullException(\"profile\");
\t\t\t}
\t\t\tDeterministicRandom random = new DeterministicRandom(seed);
\t\t\tif (!profile.SosigBody.TryGetAsset(out ItemDef bodyItem))
\t\t\t{
\t\t\t\tDebug.LogError(string.Format(\"Sosig body is unset or missing on profile '{0}'\", Utils.RefId(profile)));
\t\t\t\treturn null;
\t\t\t}
\t\t\tSosig sosig = (await Items.SpawnItemAsync(bodyItem, position, rotation)).GetComponent<Sosig>();
\t\t\tsosig.team = team;
\t\t\tsosig.stats = profile.Stats.GetAsset();
\t\t\tif (!sosig.stats)
\t\t\t{
\t\t\t\tsosig.stats = SosigStatsProfile.Default;
\t\t\t}
\t\t\tsosig.linkStats = profile.LinkStats.GetAsset();
\t\t\tif (!sosig.linkStats)
\t\t\t{
\t\t\t\tsosig.linkStats = SosigLinkStatsProfile.Default;
\t\t\t}
\t\t\tsosig.profile = profile;
\t\t\tif (profile.Stats.TryGetAsset(out SosigStatsProfile statsProfile))
\t\t\t{
\t\t\t\tSosigBody sosigBody = sosig.body;
\t\t\t\tsosigBody.SetMustard((!(sosigBody.hasMustard = statsProfile.HasMustard)) ? 100f : statsProfile.MustardVolume);
\t\t\t\tfloat naniteGrowthAmount = statsProfile.NaniteGrowthAmount;
\t\t\t\tsosig.body.damageRenderer.enableBlood = statsProfile.HasMustard;
\t\t\t\tif (0f < naniteGrowthAmount && sosig.TryGetComponent<SosigNaniteGrowths>(out SosigNaniteGrowths naniteGrowths))
\t\t\t\t{
\t\t\t\t\tnaniteGrowths.growthAmount = statsProfile.NaniteGrowthAmount;
\t\t\t\t}
\t\t\t}
\t\t\tif (profile.Outfit.TryGetAsset(out SosigOutfitProfile outfitProfile))
\t\t\t{
\t\t\t\tList<ItemDef> outfit = outfitProfile.GetOutfit(random.Int);
\t\t\t\tfor (int i = 0; i < outfit.Count; i++)
\t\t\t\t{
\t\t\t\t\tGameObject wearable = await Items.SpawnItemAsync(outfit[i], Vector3.zero, Quaternion.identity);
\t\t\t\t\tItems.SetScoreableLoot(wearable);
\t\t\t\t\tsosig.body.WearWearable(wearable.GetComponent<SosigWearable>());
\t\t\t\t}
\t\t\t}
\t\t\tfloat value = random.Value;
\t\t\tfloat leftHandedIncidence = profile.LeftHandedIncidence;
\t\t\tbool leftHanded = value < leftHandedIncidence;
\t\t\tsosig.hands.dominantHandSide = ((!(value < leftHandedIncidence)) ? SosigHands.Side.Right : SosigHands.Side.Left);
\t\t\tif (profile.Equipment.TryGetAsset(out ILootAsset lootAsset))
\t\t\t{
\t\t\t\tCG__c__DisplayClass38_0 equipment = default;
\t\t\t\tequipment.equipmentList = lootAsset.GetLoot(random.Int);
\t\t\t\tbool removeTreasure = Singleton<Facility>.I != null && Facility.Run != null && !Facility.Run.config.GetMode().keepExtractedLoot;
\t\t\t\tfor (int j = equipment.equipmentList.Count - 1; j >= 0; j--)
\t\t\t\t{
\t\t\t\t\tif (equipment.equipmentList[j] == null)
\t\t\t\t\t{
\t\t\t\t\t\tcontinue;
\t\t\t\t\t}
\t\t\t\t\tif (noLoot && !equipment.equipmentList[j].HasProperty<ItemSosigHoldableDef>())
\t\t\t\t\t{
\t\t\t\t\t\tequipment.equipmentList.RemoveAt(j);
\t\t\t\t\t}
\t\t\t\t\telse if (removeTreasure && equipment.equipmentList[j].TryGetProperty(out ItemLootDef lootDef) && lootDef.Treasure)
\t\t\t\t\t{
\t\t\t\t\t\tequipment.equipmentList.RemoveAt(j);
\t\t\t\t\t}
\t\t\t\t}
\t\t\t\tfor (int k = 0; k < 2; k++)
\t\t\t\t{
\t\t\t\t\tItemSosigHoldableDef.Type type;
\t\t\t\t\tif (k != 0)
\t\t\t\t\t{
\t\t\t\t\t\tif (!profile.HoldInHandLeft)
\t\t\t\t\t\t{
\t\t\t\t\t\t\tcontinue;
\t\t\t\t\t\t}
\t\t\t\t\t\ttype = profile.HoldTypeLeft;
\t\t\t\t\t}
\t\t\t\t\telse
\t\t\t\t\t{
\t\t\t\t\t\tif (!profile.HoldInHandRight)
\t\t\t\t\t\t{
\t\t\t\t\t\t\tcontinue;
\t\t\t\t\t\t}
\t\t\t\t\t\ttype = profile.HoldTypeRight;
\t\t\t\t\t}
\t\t\t\t\tItemDef heldItem = CG_SpawnSosigAsync_g__TakeEquipment_38_0(type, ref equipment);
\t\t\t\t\tif (!heldItem)
\t\t\t\t\t{
\t\t\t\t\t\tcontinue;
\t\t\t\t\t}
\t\t\t\t\tSosigHands.Hand hand = sosig.hands.GetHand((leftHanded != (k == 0)) ? SosigHands.Side.Right : SosigHands.Side.Left);
\t\t\t\t\tGameObject holdable = await Items.SpawnItemAsync(heldItem, hand.GetDefaultHoldPos, Quaternion.identity);
\t\t\t\t\tItems.SetScoreableLoot(holdable);
\t\t\t\t\thand.Grab(holdable.GetComponent<SosigHoldable>());
\t\t\t\t}
\t\t\t\tfor (int m = 0; m < equipment.equipmentList.Count; m++)
\t\t\t\t{
\t\t\t\t\tif ((bool)equipment.equipmentList[m])
\t\t\t\t\t{
\t\t\t\t\t\tGameObject carried = await Items.SpawnItemAsync(equipment.equipmentList[m], Vector3.zero, Quaternion.identity);
\t\t\t\t\t\tif (!sosig.body.TryStoreInInventory(carried.GetComponent<Storable>(), easeIn: false))
\t\t\t\t\t\t{
\t\t\t\t\t\t\tUnityEngine.Object.Destroy(carried);
\t\t\t\t\t\t}
\t\t\t\t\t\tItems.SetScoreableLoot(carried); // v200609: after the store (and after the Destroy, which takes effect later)
\t\t\t\t\t}
\t\t\t\t}
\t\t\t}
\t\t\tif (profile.Behaviors != null)
\t\t\t{
\t\t\t\tfor (int n = 0; n < profile.Behaviors.Length; n++)
\t\t\t\t{
\t\t\t\t\tsosig.brain.AddBehavior(profile.Behaviors[n].GetAsset());
\t\t\t\t}
\t\t\t}
\t\t\tsosig.brain.neutralThreatAssessment = (profile.NeutralThreatAssessment.TryGetAsset(out SosigNeutralThreatAssessmentDef threatAssessment) ? threatAssessment : defaultNeutralThreatAssessment.GetAsset());
\t\t\tif (sosig.TryGetComponent<Scannable>(out Scannable scannable))
\t\t\t{
\t\t\t\tscannable.scannableDef = profile.Scannable;
\t\t\t}
\t\t\tfor (int t = 0; t < 3; t++)
\t\t\t{
\t\t\t\tsosig.body.links[t].rigidbody.AddTorque(UnityEngine.Random.insideUnitSphere * 0.25f, ForceMode.VelocityChange);
\t\t\t}
\t\t\tonSosigSpawned?.Invoke(sosig);
\t\t\tonSpawned?.Invoke(sosig);
\t\t\treturn sosig;
\t\t}
";

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    if !tree.exists(P) {
        return Ok((0, "175: Footlong not in this tree".into()));
    }
    let (_, msg) = relift(
        tree,
        P,
        "private struct CG_SpawnSosigAsync_d__38 : IAsyncStateMachine",
        r"public Awaitable<Sosig> SpawnSosigAsync\(SosigProfile profile, Vector3 position, Quaternion rotation, Team team, bool noLoot, int seed, Action<Sosig> onSpawned\)",
        NEW,
        "175: AIManager.SpawnSosigAsync",
    )?;
    Ok((0, msg))
}
