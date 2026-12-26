import { useEffect, useRef } from "react";
import type { CatalogDevice, SupportTier } from "./api";
import { hexVidPid, type CatalogDeviceView } from "./device";
import { ClearIcon } from "./Icons";

const GROUPS: { tier: SupportTier; title: string }[] = [
  { tier: "verified", title: "Проверено на устройстве" },
  { tier: "experimental", title: "Тот же протокол, не проверено" },
  { tier: "cataloged", title: "Пока только в каталоге" },
];

interface Props {
  open: boolean;
  devices: CatalogDevice[];
  onClose: () => void;
}

function groupDevices(devices: CatalogDeviceView[], tier: SupportTier): CatalogDeviceView[] {
  return devices.filter((device) => device.support === tier);
}

/** Catalog of Machenike keyboards and how far Keylume's support for each one goes. */
export function CatalogDialog({ open, devices, onClose }: Props) {
  const ref = useRef<HTMLDialogElement>(null);
  const rows = devices as CatalogDeviceView[];
  const known = new Set(GROUPS.map((group) => group.tier));
  const other = rows.filter((device) => !known.has(device.support));
  const showUsb = rows.some((device) => hexVidPid(device.vid, device.pid));

  useEffect(() => {
    const dialog = ref.current;
    if (!dialog) return;
    if (open && !dialog.open) dialog.showModal();
    if (!open && dialog.open) dialog.close();
  }, [open]);

  const renderTable = (items: CatalogDeviceView[], title: string) => (
    <section className="models-group" aria-label={title}>
      <h3>{title}</h3>
      <table className="models-table">
        <thead>
          <tr>
            <th scope="col">Модель</th>
            <th scope="col">Клавиш</th>
            <th scope="col">Протокол</th>
            {showUsb ? <th scope="col">USB</th> : null}
            <th scope="col">Примечание</th>
          </tr>
        </thead>
        <tbody>
          {items.map((device) => (
            <tr key={device.id}>
              <th scope="row">{device.model}</th>
              <td className="num">{device.keys > 0 ? device.keys : "нет данных"}</td>
              <td>{device.protocol}</td>
              {showUsb ? <td className="num">{hexVidPid(device.vid, device.pid) ?? "нет данных"}</td> : null}
              <td>{device.note}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </section>
  );

  return (
    <dialog
      ref={ref}
      className="models-dialog"
      aria-labelledby="models-title"
      onClose={onClose}
      onClick={(event) => {
        if (event.target === ref.current) onClose();
      }}
    >
      <div className="models-head">
        <h2 id="models-title">Клавиатуры Machenike</h2>
        <button type="button" className="icon-btn" onClick={onClose} aria-label="Закрыть список моделей" title="Закрыть">
          <ClearIcon />
        </button>
      </div>
      <p className="models-lede">
        Список моделей со страницы загрузок. Keylume управляет подсветкой проверенных клавиатур и пробует соседние модели
        того же семейства.
      </p>
      <div className="models-body">
        {GROUPS.map(({ tier, title }) => {
          const items = groupDevices(rows, tier);
          if (items.length === 0) return null;
          return <div key={tier}>{renderTable(items, title)}</div>;
        })}
        {other.length > 0 ? renderTable(other, "Другие модели из каталога") : null}
      </div>
    </dialog>
  );
}
