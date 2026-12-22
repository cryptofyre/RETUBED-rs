use crate::lib_helpers::replace_method_anchored;
use crate::native::NativeCtx;
use crate::vfs::SourceTree;
use anyhow::{Context, Result};

const REL: &str = "Footlong.Ballistics/Footlong/Ballistics/ResolveHitsJob.cs";
const MARK: &str = "REBUILT BY HAND (port/REPAIRS.md #043)";
const EXEC_ANCHOR: &str =
    "A1:85:1:2:70:e70cab70697685d6:e70cab70697685d6f87f03d8:d8b583e6c29f26a3730c5cc3";

const NEW_METHOD: &str = r#"		public unsafe void Execute(Entity entity, ref LocalTransform transform, ref Velocity velocity, ref DynamicBuffer<ProjectileEvent> events, ref DynamicBuffer<ProjectileMaterialStack> materialStack, ref ProjectileStepRemaining stepRemaining, ref ProjectileShape projectileShape, EnabledRefRW<ProjectileStepRemaining> stepEnabled, [ChunkIndexInQuery] int chunkIndex)
		{
			// REBUILT BY HAND (port/REPAIRS.md #043) from the recovered control flow; see the patch for what is inferred.
			int idx = _entityIndex++;
			if (!stepRemaining.CastActive)
			{
				SubtractDeltaTime(ref stepRemaining, stepEnabled, stepRemaining.CurStep);
				return;
			}
			Phase phase = IntegratedPhase[idx];
			float3 castVec = phase.Position - transform.Position;
			float castLen = math.length(castVec);
			float curStep = stepRemaining.CurStep;
			DynamicBuffer<ProjectileSourceCollider> sourceColliders = default;
			if (HasSourceColliders)
			{
				SourceColliders.TryGetBuffer(entity, out sourceColliders);
			}
			float3 dir = castVec / castLen;

			// 1. this step's hits: forward and backward casts (16 slots each, an empty collider ends the list),
			//    minus the colliders of the projectile's own source
			FixedList4096Bytes<RaycastHit> hits = default;
			NativeSlice<RaycastHit> forward = new NativeSlice<RaycastHit>(ForwardHits, idx << 4, 16);
			NativeSlice<RaycastHit> backward = new NativeSlice<RaycastHit>(BackwardHits, idx << 4, 16);
			foreach (RaycastHit hit in forward)
			{
				if (hit.colliderEntityId == EntityId.None) break;
				if (!ProjectileSourceCollider.Contains(sourceColliders, hit.colliderEntityId)) hits.Add(in hit);
			}
			foreach (RaycastHit hit in backward)
			{
				if (hit.colliderEntityId == EntityId.None) break;
				if (!ProjectileSourceCollider.Contains(sourceColliders, hit.colliderEntityId)) hits.Add(in hit);
			}
			// 2. look-back cast along the previous step: surfaces just passed that are not on the material stack
			float prevLen = math.length(stepRemaining.PrevCastVec);
			if (1E-06f < prevLen)
			{
				NativeSlice<RaycastHit> lookback = new NativeSlice<RaycastHit>(ForwardHits, LookbackOffset + idx << 4, 16);
				float align = math.dot(dir, stepRemaining.PrevCastVec / prevLen);
				foreach (RaycastHit hit in lookback)
				{
					if (hit.colliderEntityId == EntityId.None) break;
					int id = ColliderId(hit.colliderEntityId);
					if (OnHitStack(materialStack, id)) continue;
					if (ProjectileSourceCollider.Contains(sourceColliders, hit.colliderEntityId)) continue;
					float behind = math.dot(dir, transform.Position - (float3)hit.point);
					if (behind < 0.001f) continue;
					bool add = (0.999f < align && behind <= prevLen) || (SliceContains(backward, id) && !SliceContains(forward, id));
					if (add) hits.Add(in hit);
				}
			}
			if (hits.Length >= 2)
			{
				RaycastHitComparer comp = default;
				comp.Reference = transform.Position;
				NativeSortExtension.Sort((RaycastHit*)hits.Buffer, hits.Length, comp);
			}
			if (!hits.IsEmpty)
			{
				// 3. keep the group of hits at the closest point
				int n = 1;
				while (n < hits.Length && !(Dynamics.HitOffsetDistance < math.length((float3)hits[n].point - (float3)hits[n - 1].point)))
				{
					n++;
				}
				hits.Length = n;
				// 4. coincident entry/exit faces of the same material (a zero-thickness pass): update the stack, drop them
				FixedList512Bytes<Entity> materials = default;
				foreach (RaycastHit hit in hits)
				{
					materials.Add(Dynamics.LookupPhysicsData(ColliderId(hit.colliderEntityId), EntityLinkLookup));
				}
				ulong pairs = 0uL;
				for (int i = hits.Length - 1; i >= 1; i--)
				{
					for (int j = i - 1; j >= 0; j--)
					{
						if (math.dot((float3)hits[j].normal, (float3)hits[i].normal) < -0.99f && materials[j] == materials[i])
						{
							pairs |= (1uL << i) | (1uL << j);
							break;
						}
					}
				}
				FixedList512Bytes<int> entered = default;
				FixedList512Bytes<int> exited = default;
				for (int k = hits.Length - 1; k >= 0; k--)
				{
					if (((pairs >> k) & 1) != 0)
					{
						RaycastHit hit = hits[k];
						int id = ColliderId(hit.colliderEntityId);
						if (math.dot(dir, (float3)hit.normal) < 0f) entered.Add(in id);
						else exited.Add(in id);
						hits.RemoveAt(k);
					}
				}
				foreach (int id in entered)
				{
					ProjectileMaterialStack elem = default;
					elem.ColliderID = id;
					elem.TransformState = null;
					materialStack.Add(elem);
				}
				foreach (int id in exited)
				{
					RemoveFromHitStack(materialStack, id);
				}
			}

			// 5. advance to the hit (time of impact from the integrated phase) or to the end of the step
			float stepDt;
			float3 newPos;
			float3 newVel;
			if (!hits.IsEmpty)
			{
				float3 hitPoint = hits[hits.Length - 1].point;
				(float, float3) toi = Dynamics.InverseIntegrate(stepRemaining.RemainingDeltaTime, velocity.CurrentVelocity, phase.Velocity, hitPoint - transform.Position);
				float3 cur = velocity.CurrentVelocity;
				if (toi.Item1 < 0f)
				{
					stepDt = 0f;
					newVel = cur;
				}
				else
				{
					stepDt = toi.Item1;
					newVel = toi.Item2;
				}
				if (math.length(cur) < 0.01f && math.length(hitPoint - transform.Position) < 0.01f)
				{
					SubtractDeltaTime(ref stepRemaining, stepEnabled, curStep);
					return;
				}
				newPos = hitPoint;
			}
			else
			{
				stepDt = curStep;
				newPos = phase.Position;
				newVel = phase.Velocity;
			}
			SubtractDeltaTime(ref stepRemaining, stepEnabled, stepDt);
			float3 oldVel = velocity.CurrentVelocity;
			float3 oldPos = transform.Position;
			transform.Position = newPos;
			velocity.CurrentVelocity = newVel;
			stepRemaining.PrevCastVec = transform.Position - oldPos;
			projectileShape.Tumble += stepDt * velocity.RotVelocity;
			ProjectileEvent last = events.Length > 0 ? events[events.Length - 1] : default;
			float speed = math.length(velocity.CurrentVelocity);
			float massEroded = projectileShape.MassKgEroded;
			if (materialStack.Length >= 1)
			{
				// tumbling while traveling through the material the projectile is inside
				BallisticMaterial inside = LookupPhysicsData[Dynamics.LookupPhysicsData(ColliderId(materialStack[materialStack.Length - 1].ColliderID), EntityLinkLookup)];
				velocity.RotVelocity += speed * inside.InternalTumble / (massEroded * projectileShape.TotalLengthMeters) * math.length(transform.Position - oldPos);
			}

			if (!hits.IsEmpty)
			{
				// 6. the material of the impact: the first face the projectile enters (else the first hit), averaged
				//    (thickness-weighted) with the other entered faces at the same point
				bool anyEnter = false;
				foreach (RaycastHit hit in hits)
				{
					anyEnter |= math.dot(dir, (float3)hit.normal) < 0f;
				}
				int firstEnter = 0;
				if (anyEnter)
				{
					while (0f <= math.dot(dir, (float3)hits[firstEnter].normal))
					{
						firstEnter++;
					}
				}
				RaycastHit primary = hits[firstEnter];
				BallisticMaterial bmat = LookupPhysicsData[Dynamics.LookupPhysicsData(ColliderId(primary.colliderEntityId), EntityLinkLookup)];
				float thickness = bmat.Thickness;
				if (hits.Length >= 2 && math.isfinite(thickness))
				{
					float sumT2 = thickness * thickness;
					float sumDensity = bmat.Density * thickness;
					float sumPen = bmat.PenetrationEnergyPerCm3 * thickness;
					float sumIntRough = thickness * bmat.InternalRoughness;
					float sumElast = thickness * bmat.RicochetElasticity;
					float sumSurf = thickness * bmat.SurfaceRoughness;
					float sumHard = thickness * bmat.Hardness;
					float sumT = thickness;
					bool infinite = false;
					for (int k = 0; k < hits.Length; k++)
					{
						if (k == firstEnter) continue;
						RaycastHit h = hits[k];
						if (anyEnter && 0f <= math.dot(dir, (float3)h.normal)) continue;
						BallisticMaterial m = LookupPhysicsData[Dynamics.LookupPhysicsData(ColliderId(h.colliderEntityId), EntityLinkLookup)];
						if (!math.isfinite(m.Thickness))
						{
							infinite = true;
							continue;
						}
						float t = m.Thickness;
						sumT2 = t * t + sumT2;
						sumSurf = m.SurfaceRoughness * t + sumSurf;
						sumIntRough = m.InternalRoughness * t + sumIntRough;
						sumDensity = m.Density * t + sumDensity;
						sumPen = m.PenetrationEnergyPerCm3 * t + sumPen;
						sumElast = m.RicochetElasticity * t + sumElast;
						sumHard = m.Hardness * t + sumHard;
						sumT += t;
					}
					float inv = (sumT <= 0f) ? 0f : (1f / sumT);
					bmat.Density = sumDensity * inv;
					bmat.PenetrationEnergyPerCm3 = sumPen * inv;
					bmat.InternalRoughness = inv * sumIntRough;
					bmat.SurfaceRoughness = inv * sumSurf;
					bmat.RicochetElasticity = inv * sumElast;
					bmat.Thickness = inv * sumT2;
					bmat.Hardness = inv * sumHard;
					if (infinite)
					{
						bmat.Thickness = float.PositiveInfinity;
					}
				}
				Unity.Mathematics.Random rand = Unity.Mathematics.Random.CreateFromIndex((uint)(idx + RandomSeed));

				// 7. response: ricochet, penetration, or (no face entered) plain exit
				float3 outVel;
				float speedAfterShell;
				bool penetrated;
				ProjectileEventType hitType;
				float massAfter;
				float massAfterShell;
				if (anyEnter)
				{
					float3 normal = hits[0].normal;
					float best = math.dot(dir, normal);
					for (int k = 1; k < hits.Length; k++)
					{
						float3 nk = hits[k].normal;
						float dk = math.dot(dir, nk);
						if (dk < best)
						{
							best = dk;
							normal = nk;
						}
					}
					float3 rn = Dynamics.HemisphereRandom(normal, bmat.SurfaceRoughness, ref rand);
					bool ricochet = false;
					outVel = default;
					speedAfterShell = speed;
					penetrated = false;
					hitType = ProjectileEventType.Ricochet;
					massAfter = massEroded;
					massAfterShell = massEroded;
					float minRicochetAngle = bmat.MinRicochetAngle;
					if (minRicochetAngle < 90f)
					{
						float d = math.dot(dir, rn);
						float ad = math.abs(d);
						if (ad <= math.sin((90f - minRicochetAngle) * ((float)Math.PI / 180f)))
						{
							float elasticity = bmat.RicochetElasticity;
							float3 vn = rn * d * speed;
							float restitution = bmat.RicochetRestitutionMinMax.y + ad * (bmat.RicochetRestitutionMinMax.x - bmat.RicochetRestitutionMinMax.y);
							float3 v = (velocity.CurrentVelocity - vn - vn * elasticity) * restitution;
							if (math.lengthsq(v) < 0.01f)
							{
								ECB.AddComponent<ProjectileFrozen>(chunkIndex, entity);
								v = float3.zero;
							}
							outVel = v;
							ricochet = true;
						}
					}
					if (!ricochet)
					{
						Dynamics.ProjectileImpactProperties impact = default;
						float vShell = speed;
						float mShell = massEroded;
						if (0f < speed && bmat.HasShell)
						{
							Dynamics.GetImpactPropertiesShell(ref impact, ref projectileShape, ref bmat);
							if (0.001f < impact.areaMm2)
							{
								Penetrate(ref impact, ref projectileShape, ref bmat, true, speed, out vShell, out mShell);
							}
						}
						float vCore;
						float mCore;
						if (0f < vShell)
						{
							Dynamics.GetImpactProperties(ref impact, ref projectileShape, ref bmat);
							if (0.001f < impact.areaMm2)
							{
								Penetrate(ref impact, ref projectileShape, ref bmat, false, vShell, out vCore, out mCore);
							}
							else
							{
								mCore = impact.projectileMassKg;
								vCore = vShell;
							}
						}
						else
						{
							vCore = vShell;
							mCore = massEroded;
						}
						float3 deviated = Dynamics.HemisphereRandom(math.normalizesafe(velocity.CurrentVelocity), bmat.InternalRoughness * 0.5f, ref rand);
						outVel = deviated * vCore;
						if (vCore <= 0f)
						{
							ECB.AddComponent<ProjectileFrozen>(chunkIndex, entity);
						}
						speedAfterShell = vShell;
						penetrated = true;
						hitType = ProjectileEventType.Enter;
						massAfter = mCore;
						massAfterShell = mShell;
					}
					// tumbling from the impact itself (more for glancing hits)
					float3 cv = velocity.CurrentVelocity;
					float lsq = math.lengthsq(cv);
					float rinv = 1f / math.sqrt(lsq);
					float3 vdir = (1.1754944E-38f < lsq) ? (cv * rinv) : float3.zero;
					velocity.RotVelocity += speed / (projectileShape.MassKg * projectileShape.TotalLengthMeters) * (bmat.SurfaceTumble * (1f - math.abs(math.dot(vdir, (float3)primary.normal))));
				}
				else
				{
					outVel = velocity.CurrentVelocity;
					speedAfterShell = speed;
					penetrated = true;
					hitType = ProjectileEventType.Exit;
					massAfter = massEroded;
					massAfterShell = massEroded;
				}
				velocity.CurrentVelocity = outVel;

				// 8. per hit (last to first): material stack, event, shards, bullet hole
				int count = hits.Length;
				float speedRatio = speedAfterShell / speed;
				ProjectileEventType lastType = last.Type;
				int lastDepth = last.Depth;
				RaycastHit lastHit = last.Hit;
				for (int k = count; k >= 1; k--)
				{
					RaycastHit hit = hits[k - 1];
					float d = math.dot(dir, (float3)hit.normal);
					bool changed = true;
					if (penetrated)
					{
						if (!(d < 0f))
						{
							changed = RemoveFromHitStack(materialStack, ColliderId(hit.colliderEntityId));
						}
						else
						{
							ProjectileMaterialStack elem = default;
							elem.ColliderID = hit.colliderEntityId;
							elem.TransformState = null;
							materialStack.Add(elem);
						}
					}
					float3 cur = velocity.CurrentVelocity;
					float3 vBefore = (count == 1) ? newVel : (newVel + (cur - newVel) * ((float)(k - 1) / (float)count));
					float3 vAfter = (count != 1) ? (newVel + (cur - newVel) * ((float)k / (float)count)) : cur;
					bool duplicate = hitType == lastType && lastHit.colliderEntityId == hit.colliderEntityId && math.length((float3)hit.point - (float3)lastHit.point) < 0.01f;
					if (!duplicate)
					{
						ProjectileEventType type = changed ? hitType : ProjectileEventType.Move;
						int depth = (type == ProjectileEventType.Ricochet || type == ProjectileEventType.Enter) ? (lastDepth + 1) : lastDepth;
						EntityId insideId = (materialStack.Length != 0) ? materialStack[materialStack.Length - 1].ColliderID : default;
						events.Add(new ProjectileEvent(entity, vBefore, vBefore * speedRatio, vAfter, massEroded, massAfterShell, massAfter, hit, type, CurTime, insideId, depth));
						lastType = type;
						lastDepth = depth;
						lastHit = hit;
					}
					Entity shardPrefab = bmat.ShardPrefab;
					if (shardPrefab != Entity.Null)
					{
						rand.state ^= rand.state << 13;
						rand.state ^= rand.state >> 17;
						rand.state ^= rand.state << 5;
						int shards = (int)((rand.state >> 31) + 3);
						float3 shardVel = newVel / math.sqrt((float)shards);
						float roughness = bmat.SurfaceRoughness;
						for (int s = shards; s >= 1; s--)
						{
							Entity e = ECB.Instantiate(chunkIndex, shardPrefab);
							float3 v = Dynamics.RandomReflect(shardVel, hit.normal, roughness, ref rand);
							ECB.SetComponent(chunkIndex, e, new LocalTransform { Position = transform.Position, Scale = 1f, Rotation = quaternion.identity });
							ECB.SetComponent(chunkIndex, e, new Velocity { InitialVelocity = float3.zero, CurrentVelocity = v, RotVelocity = 0f });
							if (LookupProjectileSource.TryGetComponent(entity, out ProjectileSource source))
							{
								ECB.SetComponent(chunkIndex, e, source);
							}
						}
					}
					if (d < 0f && penetrated)
					{
						Entity bulletHole = bmat.BulletHole;
						if (bulletHole != Entity.Null && materialStack.Length == 1)
						{
							Entity e2 = ECB.Instantiate(chunkIndex, bulletHole);
							float3 cv = velocity.CurrentVelocity;
							float3 fwd = cv * (1f / math.sqrt(math.lengthsq(cv)));
							quaternion rot = quaternion.LookRotationSafe(fwd, new float3(0f, 1f, 0f));
							ECB.SetComponent(chunkIndex, e2, new LocalTransform { Position = transform.Position, Scale = 1f, Rotation = rot });
						}
					}
				}

				// 9. leave the surface: just past it after a penetration/exit, back out of every face after a ricochet
				float offset;
				if (penetrated)
				{
					offset = Dynamics.HitOffsetDistance;
				}
				else
				{
					float back = 0f;
					foreach (RaycastHit hit in hits)
					{
						float3 p = hit.point;
						float3 nrm = hit.normal;
						float s = math.dot(nrm, transform.Position - p);
						if (!(Dynamics.HitOffsetDistance <= s))
						{
							float t = (Dynamics.HitOffsetDistance - s) / math.dot(dir, nrm);
							if (!float.IsNaN(t) && !(back < t))
							{
								back = t;
							}
						}
					}
					float negLen = 0f - castLen;
					offset = (!((negLen < back) | float.IsNaN(castLen))) ? negLen : back;
				}
				float3 finalPos = dir * offset + transform.Position;
				float3 moved = finalPos - oldPos;
				transform.Position = finalPos;
				stepRemaining.PrevCastVec = moved;
				stepRemaining.TotalTravelDistance = math.length(moved) + stepRemaining.TotalTravelDistance;
				return;
			}

			// 10. no hit this step: a Move event once the projectile is 1 cm from the previous event
			stepRemaining.TotalTravelDistance += math.length(stepRemaining.PrevCastVec);
			if (0.01f < math.length(newPos - (float3)last.Hit.point))
			{
				RaycastHit moveHit = default;
				moveHit.point = transform.Position;
				EntityId insideCollider = (materialStack.Length != 0) ? materialStack[materialStack.Length - 1].ColliderID : default;
				events.Add(new ProjectileEvent(entity, oldVel, oldVel, velocity.CurrentVelocity, massEroded, massEroded, massEroded, moveHit, ProjectileEventType.Move, CurTime, insideCollider, last.Depth));
			}
		}

		// Port-added (port/REPAIRS.md #043): the penetration step the recovered Execute repeats four times (shell/core,
		// before/after the penetrator takes over): expand, erode, lose the penetration energy; if that stops the
		// projectile (or erodes it away) and the threshold is finite, let the penetrator continue.
		private static void Penetrate(ref Dynamics.ProjectileImpactProperties impact, ref ProjectileShape shape, ref BallisticMaterial bmat, bool useShell, float speed, out float velocityAfter, out float massAfter)
		{
			if (Dynamics.ExpandProjectile(ref impact, ref shape, ref bmat, useShell, speed))
			{
				Impact(ref impact, ref shape, ref bmat, useShell);
			}
			Dynamics.ErodeProjectile(ref impact, ref shape);
			float threshold = impact.penetrationThresholdJ;
			massAfter = impact.projectileMassKg;
			velocityAfter = Dynamics.VelocityAfterPenetration(speed, massAfter, impact.targetMassKg, threshold);
			if ((velocityAfter <= 0f || 1f <= shape.Erosion) && Math.Abs(threshold) != float.PositiveInfinity && shape.ApplyPenetrator())
			{
				Impact(ref impact, ref shape, ref bmat, useShell);
				if (Dynamics.ExpandProjectile(ref impact, ref shape, ref bmat, useShell, speed))
				{
					Impact(ref impact, ref shape, ref bmat, useShell);
				}
				Dynamics.ErodeProjectile(ref impact, ref shape);
				massAfter = impact.projectileMassKg;
				velocityAfter = Dynamics.VelocityAfterPenetration(speed, massAfter, impact.targetMassKg, impact.penetrationThresholdJ);
			}
		}

		private static void Impact(ref Dynamics.ProjectileImpactProperties impact, ref ProjectileShape shape, ref BallisticMaterial bmat, bool useShell)
		{
			if (useShell) Dynamics.GetImpactPropertiesShell(ref impact, ref shape, ref bmat);
			else Dynamics.GetImpactProperties(ref impact, ref shape, ref bmat);
		}

		private static int ColliderId(EntityId id)
		{
			return global::Footlong.PortCompat.PortRaw_Footlong_Ballistics.Get(id).m_Data;
		}"#;

pub fn run(tree: &mut SourceTree, _ctx: &mut NativeCtx<'_>) -> Result<(i32, String)> {
    let s = tree
        .get(REL)
        .with_context(|| format!("043: missing {REL}"))?
        .to_string();
    if s.contains(MARK) {
        return Ok((0, "043: already applied".into()));
    }
    let s = replace_method_anchored(&s, EXEC_ANCHOR, NEW_METHOD, "043 ResolveHitsJob.Execute")?;
    tree.set(REL, s);
    Ok((0, "043: ResolveHitsJob.Execute rebuilt".into()))
}
