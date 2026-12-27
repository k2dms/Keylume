# Каталог устройств Keylume

Источник списка: `crates/keylume-core/src/catalog.rs`. В каталоге **59** запись.

Уровни:

- **verified** — проверено на устройстве (сейчас только K500-B94).
- **experimental** — семья `258a:0049` (запись только после рукопожатия и кадра состояния `b6`), проводные модели `258a:010c` (запись только после проверки идентификатора), `258a:013b` и `258a:002a` (модель выбирает пользователь), KT68, магнитные K500-M61 и K500-M81, K500F-B81W и K600-B82W.
- **cataloged** — обнаружение или только список; Keylume не открывает устройство для записи.

USB-имя у плат `258a:0049` обычно общее. K500-B68, K600E-B87W, обе версии KG87, Air50-B84W, K500-B94W, K500A-B84W, K500E-B108, K500-B61W, K500-B61, KZ75 RGB и K600G-B97W распознаются по идентификатору в ответе на разблокировку, и их раскладка выбирается автоматически. Для остальных плат этой семьи, включая K500-B94, пользователь выбирает раскладку. В каталоге K500-B94 остаётся verified.

K600G-B97W использует тот же протокол `258a:0049`; эффекты 19 и 20, скрытые в её драйвере, Keylume не предлагает. Пакет K500-B94 ABNT2 содержит тот же идентификатор и ту же геометрию, что K500-B94, поэтому подключённая плата определяется как K500-B94.

K500-B61 использует протокол `258a:0049`: её официальный драйвер побайтно совпадает с драйвером K500-B94 и отличается только настройками (идентификатор `02 00 00 00 02 09`). Эффект 20, скрытый в этом драйвере, Keylume не предлагает. Раскладка `k500-b61` включается только если клавиатура сама сообщила этот идентификатор.

Раскладки предпросмотра берутся только из `crates/keylume-core/assets/layout-*.json` (геометрия vendor `Cfg.ini` / `KB.ini`). Если `layout` пустой, Keylume не выдумывает клавиши.

## Раскладки

| ID | Клавиш | Холст | Кто использует |
| --- | ---: | --- | --- |
| `k500-b94` | 95 | 579×199 | K500-B94 (проверено) |
| `k500-b94w` | 94 | 580×198 | K500-B94W |
| `k500-b61` | 61 | 602×200 | K500-B61 |
| `k500-b61w` | 63 | 612×204 | K500-B61W |
| `k500-b68` | 69 | 638×199 | K500-B68 |
| `k500-b84` | 84 | 582×210 | K500-B84 (PID `002A`) |
| `k500-b84w` | 84 | 561×215 | K500-B84W, K500A-B84W |
| `air50-b84w` | 84 | 605×228 | Air50-B84W; у записи Air50 в каталоге та же раскладка |
| `k500b-b87` | 87 | 586×260 | K500B-B87 (PID `013B`) |
| `k600e-b87w` | 88 | 581×207 | K600E-B87W; у записи K600E та же раскладка |
| `kg87` | 88 | 605×216 | KG87 Tri-Mode |
| `kg87-wired` | 89 | 605×216 | KG87 Wired |
| `k500e-b108` | 108 | 643×184 | K500E-B108 |
| `k500-pro` | 95 | 670×232 | K500 Pro-B94 (проводная) |
| `kg98` | 97 | 709×252 | KG98 (проводная) |
| `kz75-rgb` | 82 | 568×228 | KZ75 RGB |
| `k500-pro-b94w` | 95 | 675×239 | K500 Pro-B94W Tri-Mode |
| `k600t` | 82 | 604×267 | K600T B82W |
| `kg75` | 80 | 606×257 | KG75 |
| `kz75` | 82 | 587×235 | KZ75 |
| `kz104` | 104 | 659×222 | KZ104 |
| `k500f-b81-white` | 82 | 573×237 | K500F-B81 Wired White |
| `k500-m61` | 61 | 976×346 | K500-M61 |
| `k500-m81` | 81 | 908×380 | K500-M81 |
| `kt68` | 68 | 676×204 | KT68 |
| `k600g-b97w` | 97 | 646×202 | K600G-B97W |
| `k500f-b81w` | 81 | 495×203 | K500F-B81W Tri-Mode |
| `k600-b82w` | 82 | 646×261 | K600-B82W (без ручки громкости) |

Для автоматически определённой платы используется только её раскладка. Для остальных writable-плат `258a:0049` UI предлагает 12 раскладок (без `k500-b61`, `kz75-rgb`, `k600g-b97w` и раскладок других протоколов). Раскладка по умолчанию для предпросмотра — `k500-b94`, пока пользователь не подтвердит выбор.

Нет раскладки: `sinowealth-258a0049`, K600G (кроме B97W), GK80, K7 Pro и все cataloged-модели без `layout_id` в таблице ниже.

## Сканируемые USB ID

| VID:PID | Запись | Семейство |
| --- | --- | --- |
| `258a:0049` | да, после рукопожатия | `sinowealth-258a-0049` |
| `258a:010c` | только пять перечисленных ниже моделей `258a:010c` после проверки идентификатора | `sinowealth-258a-010c` |
| `258a:013b` | да, после чтения состояния и выбора модели | `sinowealth-258a-013b` |
| `258a:002a` | да, после чтения состояния и выбора модели | `sinowealth-258a-002a` |
| `05ac:024f` | только если USB-имя `KT68 RGB` | `kt68-05ac-024f` |
| `0416:7372`, `0416:7402`, `0416:7472`–`7474`, `4a4c:e987`, `4a4c:e988`, `1fc9:0091` | только K500-M61 и K500-M81 после проверки имени модели | `witmod-magnetic` |
| `320f:511b` | да, после чтения активного профиля | `evision-320f-511b` |
| `3151:4015` | только K600-B82W после проверки номера устройства | `yc3121-3151-4015` |
| `2e3c:c365` | нет | `raid68-2e3c-c365` |

## Модели

`keys = 0` значит «нет данных в каталоге», а не пустая клавиатура.

| ID | Модель | Уровень | USB | Клавиш | Раскладка |
| --- | --- | --- | --- | ---: | --- |
| `k500-b94` | Machenike K500-B94 | verified | `258a:0049` | 95 | `k500-b94` |
| `sinowealth-258a0049` | Sinowealth Gaming Keyboard 258a:0049 | experimental | `258a:0049` | 0 | — |
| `k500-b61` | Machenike K500-B61 | experimental | `258a:0049` | 61 | `k500-b61` |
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
| `k600g` | Machenike K600G | cataloged | `258a:0049` | 0 | — |
| `gk80` | Machenike GK80 | experimental | `258a:0049` | 0 | — |
| `k7-pro` | Machenike K7 Pro | experimental | `258a:0049` | 0 | — |
| `k500-pro` | Machenike K500 Pro-B94 | experimental | `258a:010c` | 95 | `k500-pro` |
| `kg98` | Machenike KG98 | experimental | `258a:010c` | 97 | `kg98` |
| `k98-pro` | Machenike K98 Pro | cataloged | `258a:010c` | 0 | — |
| `k500f` | Machenike K500F | cataloged | `258a:010c` | 0 | — |
| `k500f-b94` | Machenike K500F-B94 | cataloged | `258a:010c` | 0 | — |
| `k500b-b87` | Machenike K500B-B87 | experimental | `258a:013b` | 87 | `k500b-b87` |
| `k500-b84` | Machenike K500-B84 | experimental | `258a:002a` | 84 | `k500-b84` |
| `k7` | Machenike K7 | cataloged | `05ac:024f` | 0 | — |
| `k600t` | Machenike K600T B82W | experimental | `258a:010c` | 82 | `k600t` |
| `raid68` | Machenike Raid68 | cataloged | `2e3c:c365` | 68 | — |
| `k500-m61` | Machenike K500-M61 | experimental | — | 61 | `k500-m61` |
| `k500-m81` | Machenike K500-M81 | experimental | — | 81 | `k500-m81` |
| `k500` | Machenike K500 | cataloged | — | 0 | — |
| `k500e` | Machenike K500E | cataloged | — | 0 | — |
| `k500w` | Machenike K500W | cataloged | — | 0 | — |
| `k500f-b81` | Machenike K500F-B81 | cataloged | — | 81 | — |
| `air50` | Machenike Air50 | cataloged | — | 84 | `air50-b84w` |
| `k1` | Machenike K1 | cataloged | `0c45:5004` | 104 | — |
| `k600` | Machenike K600 | cataloged | — | 0 | — |
| `k600-b82w` | Machenike K600-B82W | experimental | `3151:4015` | 82 | `k600-b82w` |
| `k600e` | Machenike K600E | cataloged | — | 0 | `k600e-b87w` |
| `k600g-b97w` | Machenike K600G-B97W | experimental | `258a:0049` | 97 | `k600g-b97w` |
| `k600s` | Machenike K600S | cataloged | — | 0 | — |
| `k600-lite` | Machenike K600 Lite | cataloged | — | 100 | — |
| `k600-gen2` | Machenike K600 Gen2 | cataloged | — | 0 | — |
| `kg75` | Machenike KG75 | experimental | `258a:010c` | 80 | `kg75` |
| `kt68` | Machenike KT68 | experimental | `05ac:024f` | 68 | `kt68` |
| `kt68-pro` | Machenike KT68 Pro | cataloged | — | 68 | — |
| `kt84` | Machenike KT84-B84W | cataloged | `0c45:8009` | 84 | — |
| `kz75` | Machenike KZ75 | experimental | `258a:013b` | 82 | `kz75` |
| `kz104` | Machenike KZ104 | experimental | `258a:013b` | 104 | `kz104` |
| `lancer68-pro` | Machenike Lancer68 Pro | cataloged | — | 68 | — |
| `ck600` | Machenike CK600 | cataloged | — | 0 | — |
| `k520` | Machenike K520 | cataloged | — | 0 | — |
| `kz75-rgb` | Machenike KZ75 RGB | experimental | `258a:0049` | 82 | `kz75-rgb` |
| `k500-pro-b94w` | Machenike K500 Pro-B94W Tri-Mode | experimental | `258a:010c` | 95 | `k500-pro-b94w` |
| `k500-b94-abnt2` | Machenike K500-B94 ABNT2 | cataloged | `258a:0049` | 95 | — |
| `k500f-b81-rgb` | Machenike K500F-B81 Wired RGB | cataloged | `258a:010c` | 82 | — |
| `k500f-b81-white` | Machenike K500F-B81 Wired White | experimental | `258a:002a` | 82 | `k500f-b81-white` |
| `k500f-b81w` | Machenike K500F-B81W Tri-Mode | experimental | `320f:511b` | 81 | `k500f-b81w` |
| `k500f-b94w` | Machenike K500F-B94W | cataloged | `258a:010c` | 94 | — |
| `kt68-smart-screen` | Machenike KT68 Smart Screen | cataloged | `0c45:8006` | 69 | — |

Итого: 1 verified, 31 experimental, 27 cataloged.

K98 Pro, K500F, K500F-B94, K500F-B94W и K500F-B81 Wired RGB используют тот же USB ID `258a:010c`, но остаются cataloged. Беспроводной приёмник `3554:fa09` не поддерживается для записи. Из магнитных моделей поддерживаются K500-M61 и K500-M81; Raid68 и Lancer68 Pro настраиваются только через веб-конфигуратор и остаются в каталоге. KT84 остаётся в каталоге, потому что официальное приложение не читает её настройки обратно.

Официальный драйвер K600T B82W указывает `258a:010C`. USB ID `3151:4015` принадлежит K600-B82W и клавиатурам других марок, поэтому Keylume пишет только в устройства с номерами 1685 и 1721.

KT68 Smart Screen остаётся в каталоге: официальное приложение ищет `0c45:8006`, а приложенная к нему прошивка представляется как `05ac:024f` `KT68 RGB`, то есть как обычная KT68. По этим данным модель нельзя надёжно определить. Если клавиатура сообщает имя `KT68 RGB`, Keylume примет её за KT68.
