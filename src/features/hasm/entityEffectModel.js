import { createEntityReferenceIndex, relatedLinkIds } from "../entityTicket/EntityReferences";

// [REQ-03-RULE-026] Direct relationships and selected EXPERIENCE descendants,
// plus ancestor/owner context needed to render timelines; LINKs never expand transitively.
export function extractEntityEffectModel(model, entityType, entityId) {
  const index = createEntityReferenceIndex(model);
  const selected = index.entities.get(entityId);
  if (!selected || selected.type !== entityType) throw new Error("The searched entity is no longer available.");
  const ids = new Set([entityId]);
  const entity = selected.entity;
  const add = (values) => { for (const id of values ?? []) if (index.entities.has(id)) ids.add(id); };
  add(entity.personIds);
  add(entity.experienceIds);
  add(entity.parentExperienceIds);
  add(entity.relatedIds);
  add(entity.personId ? [entity.personId] : []);
  const branches = new Set();
  if (entityType === "EXPERIENCE") branches.add(entityId);
  if (entityType === "PERSON") {
    for (const experience of model.experiences ?? []) {
      if (experience.personId === entityId || experience.experienceId === entity.lifeExperienceId) branches.add(experience.experienceId);
    }
    for (const fact of model.facts ?? []) if ((fact.personIds ?? []).includes(entityId)) ids.add(fact.factId);
  }
  const children = new Map();
  for (const experience of model.experiences ?? []) {
    for (const parent of experience.parentExperienceIds ?? []) {
      if (!children.has(parent)) children.set(parent, []);
      children.get(parent).push(experience.experienceId);
    }
  }
  const pending = [...branches];
  while (pending.length) {
    for (const child of children.get(pending.pop()) ?? []) {
      if (!branches.has(child)) { branches.add(child); pending.push(child); }
    }
  }
  add([...branches]);
  for (const fact of model.facts ?? []) {
    if ((fact.experienceIds ?? []).some((id) => branches.has(id))) ids.add(fact.factId);
  }
  const relationshipSeeds = entityType === "LINK" ? [entityId] : [...ids];
  for (const id of relationshipSeeds) {
    const match = index.entities.get(id);
    if (!match) continue;
    for (const linkId of match.type === "LINK" ? [id] : relatedLinkIds(index, id, match.entity)) {
      const link = index.entities.get(linkId);
      if (link?.type !== "LINK") continue;
      ids.add(linkId);
      add(link.entity.relatedIds);
    }
  }
  for (const fact of model.facts ?? []) if (ids.has(fact.factId)) add(fact.experienceIds);
  const factsByExperience = new Map();
  for (const fact of model.facts ?? []) {
    for (const id of fact.experienceIds ?? []) {
      if (!factsByExperience.has(id)) factsByExperience.set(id, []);
      factsByExperience.get(id).push(fact);
    }
  }
  // A related EXPERIENCE without an included FACT still needs a timeline anchor.
  for (const experience of model.experiences ?? []) {
    if (!ids.has(experience.experienceId)) continue;
    const facts = factsByExperience.get(experience.experienceId) ?? [];
    if (facts.some((fact) => ids.has(fact.factId))) continue;
    const anchor = facts.sort((a, b) => (a.occurredAt ?? "").localeCompare(b.occurredAt ?? "") || a.factId.localeCompare(b.factId)).at(-1);
    if (anchor) ids.add(anchor.factId);
  }
  for (const fact of model.facts ?? []) {
    if (ids.has(fact.factId)) { add(fact.experienceIds); add(fact.personIds); }
  }
  // Ancestors are rendering context, not new seeds for descendant or LINK expansion.
  const ancestors = [...ids].filter((id) => index.entities.get(id)?.type === "EXPERIENCE");
  const visited = new Set();
  while (ancestors.length) {
    const id = ancestors.pop();
    if (visited.has(id)) continue;
    visited.add(id);
    const experience = index.entities.get(id)?.entity;
    if (!experience) continue;
    add(experience.personId ? [experience.personId] : []);
    for (const parent of experience.parentExperienceIds ?? []) {
      add([parent]);
      ancestors.push(parent);
    }
  }
  return {
    ...model,
    people: (model.people ?? []).filter((person) => ids.has(person.personId)),
    experiences: (model.experiences ?? []).filter((experience) => ids.has(experience.experienceId)),
    facts: (model.facts ?? []).filter((fact) => ids.has(fact.factId)),
    links: (model.links ?? []).filter((link) => ids.has(link.linkId)),
  };
}
