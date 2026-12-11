// Profile dropdown and actions menu in the device sub-navigation (Synapse places them top left).
import { useEffect, useRef, useState, type ReactNode } from "react";
import { ChevronDown, More, Profiles } from "../components/Icons";
import { Button } from "../components/Controls";
import { useLighting } from "./state";

export function Modal({ title, children, onClose }: { title: string; children: ReactNode; onClose: () => void }) {
  useEffect(() => {
    const k = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", k);
    return () => window.removeEventListener("keydown", k);
  }, [onClose]);
  return (
    <div className="modal-back" onPointerDown={(e) => e.target === e.currentTarget && onClose()}>
      <div className="modal" role="dialog" aria-label={title}>
        <h3 className="card-title">{title}</h3>
        {children}
      </div>
    </div>
  );
}

function NameDialog({ title, initial, onDone, onClose }: { title: string; initial: string; onDone: (n: string) => void; onClose: () => void }) {
  const [name, setName] = useState(initial);
  const ok = name.trim().length > 0;
  return (
    <Modal title={title} onClose={onClose}>
      <input className="text" autoFocus value={name} maxLength={60} onChange={(e) => setName(e.target.value)}
        onKeyDown={(e) => e.key === "Enter" && ok && (onDone(name.trim()), onClose())} />
      <div className="modal-actions">
        <Button onClick={onClose}>Cancel</Button>
        <Button primary disabled={!ok} onClick={() => { onDone(name.trim()); onClose(); }}>Save</Button>
      </div>
    </Modal>
  );
}

function usePopover() {
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    const close = (e: PointerEvent) => !ref.current?.contains(e.target as Node) && setOpen(false);
    window.addEventListener("pointerdown", close);
    return () => window.removeEventListener("pointerdown", close);
  }, [open]);
  return { open, setOpen, ref };
}

export function ProfileBar() {
  const L = useLighting();
  const list = usePopover();
  const menu = usePopover();
  const [dialog, setDialog] = useState<null | "new" | "rename" | "delete">(null);
  const backendOnly = L.backend ? undefined : "The Peripheral Studio core is not running.";
  const has = !!L.activeId;

  const item = (label: string, run: () => void, disabled = false) => (
    <button className="menu-item" disabled={disabled} onClick={() => { menu.setOpen(false); run(); }}>{label}</button>
  );

  return (
    <>
      <Profiles size={18} color="var(--text-2)" />
      <div className="popover-anchor" ref={list.ref}>
        <button className="dropdown" onClick={() => list.setOpen(!list.open)} aria-haspopup="listbox" aria-expanded={list.open} title={backendOnly}>
          <span className="ellipsis">{L.profileName}{L.dirty ? " •" : ""}</span>
          <ChevronDown size={14} />
        </button>
        {list.open && (
          <div className="menu" role="listbox" style={{ width: 260 }}>
            {L.profiles.length === 0 && <div className="menu-empty">No saved profiles yet</div>}
            {L.profiles.map((p) => (
              <button key={p.id} role="option" aria-selected={p.id === L.activeId} className={`menu-item${p.id === L.activeId ? " on" : ""}`}
                onClick={() => { list.setOpen(false); L.selectProfile(p.id); }}>
                {p.name}
                <span className="menu-meta">{p.lighting.source === "studio" ? "Studio" : "Hardware"}</span>
              </button>
            ))}
            <div className="menu-sep" />
            <button className="menu-item" disabled={!L.backend} onClick={() => { list.setOpen(false); setDialog("new"); }}>New profile from current settings…</button>
          </div>
        )}
      </div>
      <div className="popover-anchor" ref={menu.ref}>
        <button className="iconbtn" aria-label="Profile actions" onClick={() => menu.setOpen(!menu.open)} aria-haspopup="menu"><More /></button>
        {menu.open && (
          <div className="menu" role="menu" style={{ width: 220 }}>
            {item(has ? "Save" : "Save as profile…", () => (has ? L.saveProfile() : setDialog("new")), !L.backend)}
            {item("Save as new…", () => setDialog("new"), !L.backend)}
            {item("Rename…", () => setDialog("rename"), !has)}
            {item("Duplicate", () => L.duplicateProfile(), !has)}
            {item("Delete…", () => setDialog("delete"), !has)}
            <div className="menu-sep" />
            {item("Import…", () => L.importProfile(), !L.backend)}
            {item("Export…", () => L.exportProfile(), !has)}
          </div>
        )}
      </div>
      {dialog === "new" && <NameDialog title="New profile" initial={has ? `${L.profileName} copy` : "My lighting"} onDone={(n) => L.saveProfile(n)} onClose={() => setDialog(null)} />}
      {dialog === "rename" && <NameDialog title="Rename profile" initial={L.profileName} onDone={(n) => L.renameProfile(n)} onClose={() => setDialog(null)} />}
      {dialog === "delete" && (
        <Modal title="Delete profile" onClose={() => setDialog(null)}>
          <p className="muted">Delete “{L.profileName}” from this computer? The keyboard's stored lighting is not changed.</p>
          <div className="modal-actions">
            <Button onClick={() => setDialog(null)}>Cancel</Button>
            <Button primary onClick={() => { L.deleteProfile(); setDialog(null); }}>Delete</Button>
          </div>
        </Modal>
      )}
    </>
  );
}
