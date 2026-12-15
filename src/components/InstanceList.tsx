import { useEffect, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { ChevronDown, ChevronRight, ChevronsDownUp, ChevronsUpDown, FolderInput, FolderOpen, FolderPlus, MoreHorizontal, Pencil, Play, Plus, RefreshCw, Search, Star, Trash2 } from "lucide-react";
import * as api from "../api";
import type { Instance, InstanceGroups } from "../api";
import { useTranslation } from "../i18n";
import { LOADER_LABEL } from "../util";
import InstIcon from "./InstIcon";

type Section = { key: string; kind: "favorites" | "ungrouped" | "group"; id: string; name: string; items: Instance[]; collapsed: boolean };

function newId() {
  return `g${Date.now().toString(36)}${Math.random().toString(36).slice(2, 6)}`;
}

/** Lewa kolumna: wyszukiwarka, grupy (akordeon) i zwarte wiersze instancji. */
export default function InstanceList({
  instances,
  selectedId,
  playingId,
  running,
  updCounts,
  data,
  onData,
  onSelect,
  onNew,
}: {
  instances: Instance[];
  selectedId: string | null;
  playingId: string | null;
  running: boolean;
  updCounts: Record<string, number>;
  data: InstanceGroups;
  onData: (fn: (g: InstanceGroups) => InstanceGroups) => void;
  onSelect: (id: string) => void;
  onNew: () => void;
}) {
  const { t } = useTranslation();
  const [q, setQ] = useState("");
  const [menu, setMenu] = useState<{ inst: Instance; x: number; y: number } | null>(null);
  const [gmenu, setGmenu] = useState<{ id: string; x: number; y: number } | null>(null);
  const [editing, setEditing] = useState<string | null>(null);
  const [editName, setEditName] = useState("");
  const [dragId, setDragId] = useState<string | null>(null);
  const [overKey, setOverKey] = useState<string | null>(null);
  const popRef = useRef<HTMLDivElement>(null);

  const query = q.trim().toLowerCase();
  const matches = (i: Instance) => !query || `${i.name} ${i.mcVersion} ${LOADER_LABEL[i.loader]}`.toLowerCase().includes(query);

  const sections = useMemo<Section[]>(() => {
    const starred = new Set(data.starred);
    const groupIds = new Set(data.groups.map((g) => g.id));
    const list = instances.filter(matches);
    const out: Section[] = [];
    const fav = list.filter((i) => starred.has(i.id));
    if (fav.length > 0) out.push({ key: "favorites", kind: "favorites", id: "favorites", name: t("grp.favorites"), items: fav, collapsed: data.collapsedBuiltin.includes("favorites") });
    for (const g of data.groups) {
      const items = list.filter((i) => !starred.has(i.id) && data.assign[i.id] === g.id);
      if (items.length > 0 || !query) out.push({ key: g.id, kind: "group", id: g.id, name: g.name, items, collapsed: g.collapsed });
    }
    const rest = list.filter((i) => !starred.has(i.id) && !groupIds.has(data.assign[i.id]));
    if (rest.length > 0 || (!query && out.length === 0)) out.push({ key: "ungrouped", kind: "ungrouped", id: "ungrouped", name: t("grp.ungrouped"), items: rest, collapsed: data.collapsedBuiltin.includes("ungrouped") });
    return out;
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [instances, data, query, t]);

  useEffect(() => {
    if (!menu && !gmenu) return;
    const close = (e: Event) => {
      if (e.type === "mousedown" && popRef.current?.contains(e.target as Node)) return;
      setMenu(null);
      setGmenu(null);
    };
    const key = (e: KeyboardEvent) => e.key === "Escape" && close(e);
    document.addEventListener("mousedown", close);
    document.addEventListener("keydown", key);
    window.addEventListener("resize", close);
    window.addEventListener("blur", close);
    return () => {
      document.removeEventListener("mousedown", close);
      document.removeEventListener("keydown", key);
      window.removeEventListener("resize", close);
      window.removeEventListener("blur", close);
    };
  }, [menu, gmenu]);

  const allCollapsed = sections.length > 0 && sections.every((s) => s.collapsed);
  const setCollapsed = (s: { kind: Section["kind"]; id: string }, collapsed: boolean, g: InstanceGroups): InstanceGroups => {
    if (s.kind === "group") return { ...g, groups: g.groups.map((x) => (x.id === s.id ? { ...x, collapsed } : x)) };
    const rest = g.collapsedBuiltin.filter((k) => k !== s.id);
    return { ...g, collapsedBuiltin: collapsed ? [...rest, s.id] : rest };
  };
  const toggleAll = () => onData((g) => sections.reduce((acc, s) => setCollapsed(s, !allCollapsed, acc), g));
  const toggle = (s: Section) => onData((g) => setCollapsed(s, !s.collapsed, g));

  const addGroup = () => {
    const id = newId();
    onData((g) => ({ ...g, groups: [...g.groups, { id, name: t("grp.newName"), collapsed: false }] }));
    setEditing(id);
    setEditName(t("grp.newName"));
  };
  const commitRename = () => {
    const id = editing;
    const name = editName.trim().slice(0, 40);
    setEditing(null);
    if (id && name) onData((g) => ({ ...g, groups: g.groups.map((x) => (x.id === id ? { ...x, name } : x)) }));
  };
  const removeGroup = (id: string) => {
    onData((g) => ({
      ...g,
      groups: g.groups.filter((x) => x.id !== id),
      assign: Object.fromEntries(Object.entries(g.assign).filter(([, v]) => v !== id)),
    }));
  };
  const moveTo = (instId: string, groupId: string | null) =>
    onData((g) => {
      const assign = { ...g.assign };
      if (groupId) assign[instId] = groupId;
      else delete assign[instId];
      return { ...g, assign };
    });
  const toggleStar = (id: string) =>
    onData((g) => ({ ...g, starred: g.starred.includes(id) ? g.starred.filter((x) => x !== id) : [...g.starred, id] }));

  const drop = (s: Section) => {
    const id = dragId;
    setDragId(null);
    setOverKey(null);
    if (!id) return;
    if (s.kind === "favorites") onData((g) => (g.starred.includes(id) ? g : { ...g, starred: [...g.starred, id] }));
    else
      onData((g) => {
        const assign = { ...g.assign };
        if (s.kind === "group") assign[id] = s.id;
        else delete assign[id];
        return { ...g, assign, starred: g.starred.filter((x) => x !== id) };
      });
  };

  const placePop = (m: { x: number; y: number }) => ({ left: Math.min(m.x, window.innerWidth - 230), top: Math.min(m.y, window.innerHeight - 280) });

  return (
    <aside className="inst-master">
      <div className="im-top">
        <label className="im-search">
          <Search size={14} className="ic" />
          <input value={q} placeholder={t("grp.search")} spellCheck={false} onChange={(e) => setQ(e.target.value)} />
        </label>
        <div className="im-actions">
          <button className="primary sm" onClick={onNew}><Plus size={14} className="ic" />{t("grp.newInstance")}</button>
          <button className="ghost icon-only" title={t("grp.newGroup")} aria-label={t("grp.newGroup")} onClick={addGroup}><FolderPlus size={15} /></button>
          <button className="ghost icon-only" title={allCollapsed ? t("grp.expandAll") : t("grp.collapseAll")} aria-label={allCollapsed ? t("grp.expandAll") : t("grp.collapseAll")} onClick={toggleAll}>
            {allCollapsed ? <ChevronsUpDown size={15} /> : <ChevronsDownUp size={15} />}
          </button>
        </div>
      </div>

      <div className="im-scroll">
        {query && sections.every((s) => s.items.length === 0) && <p className="muted small im-none">{t("grp.noMatch")}</p>}
        {sections.map((s) => (
          <section key={s.key} className={`im-group ${overKey === s.key ? "over" : ""}`} onDragOver={(e) => { if (dragId) { e.preventDefault(); setOverKey(s.key); } }} onDragLeave={() => setOverKey((k) => (k === s.key ? null : k))} onDrop={(e) => { e.preventDefault(); drop(s); }}>
            <header className="im-ghead" onContextMenu={(e) => { if (s.kind === "group") { e.preventDefault(); setMenu(null); setGmenu({ id: s.id, x: e.clientX, y: e.clientY }); } }}>
              <button className="im-gtoggle" onClick={() => toggle(s)} aria-expanded={!s.collapsed}>
                {s.collapsed ? <ChevronRight size={14} /> : <ChevronDown size={14} />}
                {s.kind === "favorites" && <Star size={12} fill="currentColor" className="im-star-ic" />}
              </button>
              {editing === s.id ? (
                <input className="im-rename" autoFocus value={editName} maxLength={40} onChange={(e) => setEditName(e.target.value)} onBlur={commitRename} onKeyDown={(e) => { if (e.key === "Enter") commitRename(); if (e.key === "Escape") setEditing(null); }} />
              ) : (
                <button className="im-gname" onClick={() => toggle(s)} onDoubleClick={() => { if (s.kind === "group") { setEditing(s.id); setEditName(s.name); } }}>{s.name}</button>
              )}
              <span className="im-count">{s.items.length}</span>
              {s.kind === "group" && (
                <button className="im-more" aria-label={t("grp.groupMenu")} title={t("grp.groupMenu")} onClick={(e) => { const r = e.currentTarget.getBoundingClientRect(); setMenu(null); setGmenu({ id: s.id, x: r.left, y: r.bottom + 4 }); }}>
                  <MoreHorizontal size={14} />
                </button>
              )}
            </header>
            {!s.collapsed && (
              <div className="im-items">
                {s.items.length === 0 && <p className="muted small im-empty">{t("grp.dropHere")}</p>}
                {s.items.map((i) => {
                  const live = playingId === i.id && running;
                  const star = data.starred.includes(i.id);
                  return (
                    <div
                      key={i.id}
                      role="button"
                      tabIndex={0}
                      draggable
                      className={`im-row ${selectedId === i.id ? "sel" : ""} ${dragId === i.id ? "dragging" : ""}`}
                      style={{ ["--c" as string]: i.color || "#e12525" }}
                      onClick={() => onSelect(i.id)}
                      onKeyDown={(e) => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); onSelect(i.id); } }}
                      onDragStart={(e) => { setDragId(i.id); e.dataTransfer.effectAllowed = "move"; e.dataTransfer.setData("text/plain", i.id); }}
                      onDragEnd={() => { setDragId(null); setOverKey(null); }}
                      onContextMenu={(e) => { e.preventDefault(); setGmenu(null); setMenu({ inst: i, x: e.clientX, y: e.clientY }); }}
                    >
                      <InstIcon inst={i} size={34} radius={9} />
                      <div className="im-text">
                        <b title={i.name}>{i.name}</b>
                        <small>{i.mcVersion} · {i.loader === "vanilla" ? "Vanilla" : LOADER_LABEL[i.loader]}</small>
                      </div>
                      {live && <span className="im-badge run" title={t("inst.running")}><Play size={9} fill="currentColor" /></span>}
                      {!!updCounts[i.id] && <span className="im-badge upd" title={t("inst.updates", { n: updCounts[i.id] })}><RefreshCw size={9} /></span>}
                      <button className={`im-star ${star ? "on" : ""}`} aria-label={star ? t("grp.unstar") : t("grp.star")} title={star ? t("grp.unstar") : t("grp.star")} onClick={(e) => { e.stopPropagation(); toggleStar(i.id); }}>
                        <Star size={13} fill={star ? "currentColor" : "none"} />
                      </button>
                    </div>
                  );
                })}
              </div>
            )}
          </section>
        ))}
      </div>

      {(menu || gmenu) &&
        createPortal(
          <div ref={popRef} className="menu-pop im-pop" style={placePop(menu ?? gmenu!)} onContextMenu={(e) => e.preventDefault()}>
            {menu && (
              <>
                <button onClick={() => { toggleStar(menu.inst.id); setMenu(null); }}><Star size={15} className="ic" />{data.starred.includes(menu.inst.id) ? t("grp.unstar") : t("grp.star")}</button>
                <button onClick={() => { api.openInstanceDir(menu.inst.id).catch(() => {}); setMenu(null); }}><FolderOpen size={15} className="ic" />{t("detail.openFolder")}</button>
                <div className="im-pop-label"><FolderInput size={13} className="ic" />{t("grp.moveTo")}</div>
                <button className={!data.assign[menu.inst.id] ? "cur" : ""} onClick={() => { moveTo(menu.inst.id, null); setMenu(null); }}>{t("grp.ungrouped")}</button>
                {data.groups.map((g) => (
                  <button key={g.id} className={data.assign[menu.inst.id] === g.id ? "cur" : ""} onClick={() => { moveTo(menu.inst.id, g.id); setMenu(null); }}>{g.name}</button>
                ))}
              </>
            )}
            {gmenu && (
              <>
                <button onClick={() => { const g = data.groups.find((x) => x.id === gmenu.id); if (g) { setEditing(g.id); setEditName(g.name); } setGmenu(null); }}><Pencil size={15} className="ic" />{t("grp.rename")}</button>
                <button className="danger" onClick={() => { removeGroup(gmenu.id); setGmenu(null); }}><Trash2 size={15} className="ic" />{t("grp.delete")}</button>
              </>
            )}
          </div>,
          document.body,
        )}
    </aside>
  );
}
