import type { Item, ItemGroup } from "../types";

export const defaultId = () =>
  typeof crypto !== "undefined" && "randomUUID" in crypto
    ? crypto.randomUUID()
    : `id-${Math.random().toString(36).slice(2)}`;

export interface GroupResult {
  items: Item[];
  groups: ItemGroup[];
  group: ItemGroup | null;
}

export function groupSelection(
  items: Item[],
  ids: string[],
  groups: ItemGroup[],
  options: { name?: string; makeId?: () => string; now?: number } = {}
): GroupResult {
  const makeId = options.makeId ?? defaultId;
  const now = options.now ?? Date.now();
  const unique = Array.from(new Set(ids));
  const existing = new Set(items.map((item) => item.id));
  const members = unique.filter((id) => existing.has(id));
  if (members.length < 2) {
    return { items, groups, group: null };
  }

  const memberSet = new Set(members);
  const cleaned = groups
    .map((group) => ({
      ...group,
      itemIds: group.itemIds.filter((id) => !memberSet.has(id)),
    }))
    .filter((group) => group.itemIds.length >= 2);

  const group: ItemGroup = {
    id: makeId(),
    name: options.name?.trim() || `Группа ${cleaned.length + 1}`,
    itemIds: members,
    createdAt: now,
  };

  const nextItems = items.map((item) =>
    memberSet.has(item.id) ? { ...item, groupId: group.id } : item
  );

  return { items: nextItems, groups: [...cleaned, group], group };
}

export interface UngroupResult {
  items: Item[];
  groups: ItemGroup[];
}

export function ungroupSelection(
  items: Item[],
  groups: ItemGroup[],
  groupIds: string[]
): UngroupResult {
  const targets = new Set(groupIds);
  if (targets.size === 0) return { items, groups };
  const nextItems = items.map((item) =>
    item.groupId && targets.has(item.groupId) ? { ...item, groupId: null } : item
  );
  return {
    items: nextItems,
    groups: groups.filter((group) => !targets.has(group.id)),
  };
}

export function groupsForSelection(
  items: Item[],
  ids: string[]
): string[] {
  const selected = new Set(ids);
  const found = new Set<string>();
  for (const item of items) {
    if (item.groupId && selected.has(item.id)) found.add(item.groupId);
  }
  return Array.from(found);
}

export function groupMembers(items: Item[], groupId: string): string[] {
  return items.filter((item) => item.groupId === groupId).map((item) => item.id);
}

export function expandSelectionWithGroups(
  items: Item[],
  ids: string[]
): string[] {
  const result = new Set(ids);
  const groupIds = new Set(
    items
      .filter((item) => result.has(item.id) && item.groupId)
      .map((item) => item.groupId as string)
  );
  if (groupIds.size === 0) return Array.from(result);
  for (const item of items) {
    if (item.groupId && groupIds.has(item.groupId)) result.add(item.id);
  }
  return Array.from(result);
}

export function pruneGroups(groups: ItemGroup[], items: Item[]): ItemGroup[] {
  const present = new Set(items.map((item) => item.id));
  return groups
    .map((group) => ({
      ...group,
      itemIds: group.itemIds.filter((id) => present.has(id)),
    }))
    .filter((group) => group.itemIds.length >= 2);
}
