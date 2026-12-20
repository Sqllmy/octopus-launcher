import { AlertTriangle, X } from "lucide-react";
import { useTranslation } from "../i18n";
import { JVM_FLAGS, JVM_GROUPS, analyzeJvmArgs, flagOn, toggleFlag } from "../jvmFlags";

/** Edytor argumentów JVM: pole surowe (z walidacją konfliktów) + przełączniki flag z opisami. */
export default function JvmArgsEditor({ value, onChange, placeholder = "-XX:+UseG1GC -Dfoo=bar" }: { value: string; onChange: (v: string) => void; placeholder?: string }) {
  const { t } = useTranslation();
  const warns = analyzeJvmArgs(value);
  return (
    <div className="jvm-ed">
      <label className="field">
        <span>{t("settings.perf.jvmArgs")}</span>
        <div className="jvm-raw">
          <input placeholder={placeholder} spellCheck={false} value={value} onChange={(e) => onChange(e.target.value)} />
          {value && (
            <button type="button" className="ghost sm" onClick={() => onChange("")}>
              <X size={13} className="ic" />{t("common.clear")}
            </button>
          )}
        </div>
        <small className="muted">{t("settings.perf.jvmHint")}</small>
      </label>
      {warns.length > 0 && (
        <ul className="jvm-warns" role="status">
          {warns.map((w) => (
            <li key={w.code + (w.detail ?? "")}>
              <AlertTriangle size={14} className="ic" />
              <span>{t(`jvm.warn.${w.code}`)}{w.detail ? <code> {w.detail}</code> : null}</span>
            </li>
          ))}
        </ul>
      )}
      {JVM_GROUPS.map((g) => (
        <div key={g} className="jvm-group">
          <h4>{t(`jvm.group.${g}`)}</h4>
          {JVM_FLAGS.filter((f) => f.group === g).map((f) => {
            const on = flagOn(value, f);
            const range = f.min || f.max ? t("jvm.javaRange", { range: `${f.min ?? 8}${f.max ? `–${f.max}` : "+"}` }) : t("jvm.javaAll");
            return (
              <label key={f.id} className={`jvm-flag ${on ? "on" : ""}`}>
                <input type="checkbox" checked={on} onChange={(e) => onChange(toggleFlag(value, f, e.target.checked))} />
                <span className="jvm-txt">
                  <b>{t(`jvm.flag.${f.id}.name`)} {f.safe && <em className="jvm-safe">{t("jvm.safe")}</em>}</b>
                  <code>{f.args}</code>
                  <small className="muted">{t(`jvm.flag.${f.id}.desc`)}</small>
                  <small className="muted">{t(`jvm.flag.${f.id}.trade`)} · {range}</small>
                </span>
              </label>
            );
          })}
        </div>
      ))}
    </div>
  );
}
