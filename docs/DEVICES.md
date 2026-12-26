# Каталог устройств Keylume

Источник списка: `crates/keylume-core/src/catalog.rs`. В каталоге **51** запись.

Уровни:

- **verified** — проверено на устройстве (сейчас только K500-B94).
- **experimental** — семья `258a:0049` (запись только после рукопожатия и кадра состояния `b6`) или проводные K500 Pro-B94 и KG98 `258a:010c` (запись только после проверки идентификатора модели).
- **cataloged** — обнаружение или только список; Keylume не открывает устройство для записи.

USB-имя у плат `258a:0049` обычно общее. K500-B68, K600E-B87W и обе версии KG87 распознаются по идентификатору в ответе на разблокировку, и их раскладка выбирается автоматически. Для остальных плат этой семьи, включая K500-B94, пользователь выбирает раскладку. В каталоге K500-B94 остаётся verified.

K500-B61 переведена в cataloged: официальный драйвер недоступен для скачивания, а пакет прошивки не подтверждает протокол подсветки. Её раскладка больше не предлагается для записи. Поскольку K500-B61 использует общий USB ID `258a:0049`, а её внутренний идентификатор неизвестен, Keylume не может автоматически отличить подключённую K500-B61 от других неопознанных плат этой семьи.

Раскладки предпросмотра берутся только из `crates/keylume-core/assets/layout-*.json` (геометрия vendor `Cfg.ini` / `KB.ini`). Если `layout` пустой, Keylume не выдумывает клавиши.

## Раскладки

| ID | Клавиш | Холст | Кто использует |
| --- | ---: | --- | --- |
| `k500-b94` | 95 | 579×199 | K500-B94 (проверено) |
| `k500-b94w` | 94 | 580×198 | K500-B94W |
| `k500-b61` | 61 | 602×200 | K500-B61 (только каталог) |
| `k500-b61w` | 63 | 612×204 | K500-B61W |
| `k500-b68` | 69 | 638×199 | K500-B68 |
| `k500-b84` | 84 | 582×210 | K500-B84 (только каталог, PID `002A`) |
| `k500-b84w` | 84 | 561×215 | K500-B84W, K500A-B84W |
| `air50-b84w` | 84 | 605×228 | Air50-B84W; у записи Air50 в каталоге та же раскладка |
| `k500b-b87` | 87 | 586×260 | K500B-B87 (только каталог, PID `013B`) |
| `k600e-b87w` | 88 | 581×207 | K600E-B87W; у записи K600E та же раскладка |
| `kg87` | 88 | 605×216 | KG87 Tri-Mode |
| `kg87-wired` | 89 | 605×216 | KG87 Wired |
| `k500e-b108` | 108 | 643×184 | K500E-B108 |
| `k500-pro` | 95 | 670×232 | K500 Pro-B94 (проводная) |
| `kg98` | 97 | 709×252 | KG98 (проводная) |

Для автоматически определённой платы используется только её раскладка. Для остальных writable-плат `258a:0049` UI предлагает 12 раскладок (без `k500-b61`, `k500-pro` и `kg98`). Раскладка по умолчанию для предпросмотра — `k500-b94`, пока пользователь не подтвердит выбор.

Нет раскладки: `sinowealth-258a0049`, K600G, GK80, K7 Pro и все cataloged-модели без `layout_id` в таблице ниже.

## Сканируемые USB ID

| VID:PID | Запись | Семейство |
| --- | --- | --- |
| `258a:0049` | да, после рукопожатия | `sinowealth-258a-0049` |
| `258a:010c` | только K500 Pro-B94 и KG98 после проверки идентификатора | `sinowealth-258a-010c` |
| `258a:013b` | нет | `sinowealth-258a-013b` |
| `258a:002a` | нет | `sinowealth-258a-002a` |
| `05ac:024f` | нет | `k7-05ac-024f` |
| `3151:4015` | нет | `k600t-3151-4015` |
| `2e3c:c365` | нет | `raid68-2e3c-c365` |

## Модели

`keys = 0` значит «нет данных в каталоге», а не пустая клавиатура.

| ID | Модель | Уровень | USB | Клавиш | Раскладка |
| --- | --- | --- | --- | ---: | --- |
| `k500-b94` | Machenike K500-B94 | verified | `258a:0049` | 95 | `k500-b94` |
| `sinowealth-258a0049` | Sinowealth Gaming Keyboard 258a:0049 | experimental | `258a:0049` | 0 | — |
| `k500-b61` | Machenike K500-B61 | cataloged | `258a:0049` | 61 | `k500-b61` |
| `k500-b61w` | Machenike K500-B61W | experimental | `258a:0049` | 63 | `k500-b61w` |
| `k500-b68` | Machenike K500-B68 | experimental | `258a:0049` | 69 | `k500-b68` |
| `k500-b84w` | Machenike K500-B84W | experimental | `258a:0049` | 84 | `k500-b84w` |
| `k500a-b84w` | Machenike K500A-B84W | experimental | `258a:0049` | 84 | `k500-b84w` |
| `k500a-b84` | Machenike K500A-B84 | cataloged | — | 84 | — |
| `k500-b94w` | Machenike K500-B94W | experimental | `258a:0049` | 94 | `k500-b94w` |
| `k500e-b108` | Machenike K500E-B108 | experimental | `258a:0049` | 108 | `k500e-b108` |
| `k600e-b87w` | Machenike K600E-B87W | experimental | `258a:0049` | 88 | `k600e-b87w` |
| `kg87` | Machenike KG87 Tri-Mode | experimental | `258a:0049` | 88 | `kg87` |
| `kg87-wired` | Machenike KG87 Wired | experimental | `258a:0049` | 89 | `kg87-wired` |
| `air50-b84w` | Machenike Air50-B84W | experimental | `258a:0049` | 84 | `air50-b84w` |
| `k600g` | Machenike K600G | experimental | `258a:0049` | 0 | — |
| `gk80` | Machenike GK80 | experimental | `258a:0049` | 0 | — |
| `k7-pro` | Machenike K7 Pro | experimental | `258a:0049` | 0 | — |
| `k500-pro` | Machenike K500 Pro-B94 | experimental | `258a:010c` | 95 | `k500-pro` |
| `kg98` | Machenike KG98 | experimental | `258a:010c` | 97 | `kg98` |
| `k98-pro` | Machenike K98 Pro | cataloged | `258a:010c` | 0 | — |
| `k500f` | Machenike K500F | cataloged | `258a:010c` | 0 | — |
| `k500f-b94` | Machenike K500F-B94 | cataloged | `258a:010c` | 0 | — |
| `k500b-b87` | Machenike K500B-B87 | cataloged | `258a:013b` | 87 | `k500b-b87` |
| `k500-b84` | Machenike K500-B84 | cataloged | `258a:002a` | 84 | `k500-b84` |
| `k7` | Machenike K7 | cataloged | `05ac:024f` | 0 | — |
| `k600t` | Machenike K600T | cataloged | `3151:4015` | 0 | — |
| `raid68` | Machenike Raid68 | cataloged | `2e3c:c365` | 68 | — |
| `k500-m61` | Machenike K500-M61 | cataloged | — | 61 | — |
| `k500-m81` | Machenike K500-M81 | cataloged | — | 81 | — |
| `k500` | Machenike K500 | cataloged | — | 0 | — |
| `k500e` | Machenike K500E | cataloged | — | 0 | — |
| `k500w` | Machenike K500W | cataloged | — | 0 | — |
| `k500f-b81` | Machenike K500F-B81 | cataloged | — | 81 | — |
| `air50` | Machenike Air50 | cataloged | — | 84 | `air50-b84w` |
| `k1` | Machenike K1 | cataloged | — | 0 | — |
| `k600` | Machenike K600 | cataloged | — | 0 | — |
| `k600-b82w` | Machenike K600-B82W | cataloged | — | 82 | — |
| `k600e` | Machenike K600E | cataloged | — | 0 | `k600e-b87w` |
| `k600g-b97w` | Machenike K600G-B97W | cataloged | — | 97 | — |
| `k600s` | Machenike K600S | cataloged | — | 0 | — |
| `k600-lite` | Machenike K600 Lite | cataloged | — | 100 | — |
| `k600-gen2` | Machenike K600 Gen2 | cataloged | — | 0 | — |
| `kg75` | Machenike KG75 | cataloged | — | 82 | — |
| `kt68` | Machenike KT68 | cataloged | — | 68 | — |
| `kt68-pro` | Machenike KT68 Pro | cataloged | — | 68 | — |
| `kt84` | Machenike KT84 | cataloged | — | 84 | — |
| `kz75` | Machenike KZ75 | cataloged | — | 75 | — |
| `kz104` | Machenike KZ104 | cataloged | — | 104 | — |
| `lancer68-pro` | Machenike Lancer68 Pro | cataloged | — | 68 | — |
| `ck600` | Machenike CK600 | cataloged | — | 0 | — |
| `k520` | Machenike K520 | cataloged | — | 0 | — |

Итого: 1 verified, 16 experimental, 34 cataloged.

K98 Pro, K500F и K500F-B94 используют тот же USB ID `258a:010c`, но остаются cataloged. Беспроводной приёмник KG98 `3554:fa09` и магнитные модели не поддерживаются для записи.
