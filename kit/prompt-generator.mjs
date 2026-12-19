// Builds personalised AI development prompts from the templates in prompts/. Used by the app's
// prompt generator, the website and the tests; runs locally, no AI service needed.
//
// A template starts with a fields comment:
//   <!-- fields
//   NAME | Label | hint
//   -->
// and uses {{NAME}} where a value goes and {{include:_rules.md}} for shared sections.

const FIELDS_RE = /^<!--\s*fields\s*\n([\s\S]*?)-->\s*\n?/;
export const UNKNOWN = "unknown (find out)";

/** The editable fields a template declares. */
export function fieldsOf(template) {
  const m = FIELDS_RE.exec(template);
  if (!m) return [];
  return m[1].split("\n").map((l) => l.trim()).filter(Boolean).map((l) => {
    const [name, label, hint] = l.split("|").map((s) => s.trim());
    return { name, label: label || name, hint: hint || "" };
  });
}

// Personal data that must never end up in a prompt: user folders, e-mail addresses, USB instance
// paths and serial-number-like strings from device diagnostics.
const PERSONAL = [
  [/[A-Za-z]:\\Users\\[^\\\s"']+/g, "C:\\Users\\<user>"],
  [/\/(home|Users)\/[^/\s"']+/g, "/$1/<user>"],
  [/[\w.+-]+@[\w-]+\.[\w.-]+/g, "<e-mail removed>"],
  [/(USB|HID)\\VID_[0-9A-F]{4}&PID_[0-9A-F]{4}\\[^\s"',]+/gi, "$1\\VID_xxxx&PID_xxxx\\<instance removed>"],
  [/\b(serial(?: number)?\s*[:=]\s*)\S+/gi, "$1<removed>"],
];

/** Removes personal paths, e-mail addresses, USB instance ids and serials from text. */
export function scrub(text) {
  let s = String(text ?? "");
  for (const [re, rep] of PERSONAL) s = s.replace(re, rep);
  return s;
}

/**
 * Fills a template. `values` maps field names to text (blank = unknown); `includes` maps
 * include names (e.g. "_rules.md") to their text.
 */
export function generatePrompt(template, values = {}, includes = {}) {
  let body = template.replace(FIELDS_RE, "");
  body = body.replace(/\{\{include:([\w.-]+)\}\}/g, (_, name) => {
    if (!(name in includes)) throw new Error(`missing include ${name}`);
    return includes[name].trim();
  });
  const fields = new Set(fieldsOf(template).map((f) => f.name));
  body = body.replace(/\{\{([A-Z0-9_]+)\}\}/g, (_, name) => {
    if (!fields.has(name)) throw new Error(`template uses {{${name}}} without declaring it`);
    const v = scrub(values[name] ?? "").trim();
    return v || UNKNOWN;
  });
  return body.trim() + "\n";
}

/** Values for the device prompt from a connected device (as the app's device list gives it). */
export function deviceValues(d, platform) {
  const hex = (n) => n.toString(16).toUpperCase().padStart(4, "0");
  const conn = { wired: "wired (USB cable)", receiver: "2.4 GHz receiver", bluetooth: "Bluetooth" }[d.connection] ?? d.connection;
  const support = d.lighting ? `Peripheral Studio drives it (${d.definition ?? d.adapter}); improve it rather than starting over` : d.definition ? `In the device database as ${d.definition}, without lighting control` : "Recognised only (no driver, no database entry)";
  return {
    DEVICE_NAME: d.name,
    MANUFACTURER: d.vendor,
    DEVICE_TYPE: d.kind,
    CONNECTION_TYPE: conn,
    VID_PID: `${hex(d.vid)}:${hex(d.pid)}`,
    OPERATING_SYSTEM: platform ?? "",
    KNOWN_PROBLEMS: support,
    HARDWARE_AVAILABLE: "yes, connected to this computer",
  };
}
