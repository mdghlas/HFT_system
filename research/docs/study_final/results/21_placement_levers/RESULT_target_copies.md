# 21a — the target's multicast anatomy (his own decoded transactions) and what he does on contested triggers

Rows read 46,985; buy intents 6,055 (key = signal id + mint). A "round" = distinct values of the attempt byte inside one intent.

## Per lane

| lane | intents | INCLUDED copies/intent p50 (p90, max) | relays/intent p50 (max) | rounds p50 (p90, max) | slots spanned p50 (p90) | intents landed | landed copy attempt=0 share | landed copy relay (top) | landed cu_price p50 (p90) µlam/CU | share of copies carrying a priority fee |
|---|---|---|---|---|---|---|---|---|---|---|
| snipe(1/0) | 2,493 | 1 (1, 46) | 1 (7) | 1 (1, 12) | 0 (0) | 0.65 | 0.09 (None 0.00) | [('none', 474), ('jito', 323), ('node1', 269)] | 17125000 (953862431) | 0.83 |
| all | 6,055 | 1 (1, 105) | 1 (11) | 1 (1, 16) | 0 (0) | 0.48 | 0.09 (None 0.00) | [('none', 783), ('jito', 561), ('node1', 551)] | 14375000 (968835782) | 0.87 |
| copy(16) | 3,562 | 1 (1, 105) | 1 (11) | 1 (1, 16) | 0 (0) | 0.36 | 0.09 (None 0.00) | [('none', 309), ('node1', 282), ('jito', 238)] | 13894151 (1213039711) | 0.90 |

## His placed copy-lane fills (728, from target_fill_position_rows.json) by how contested the trigger's slot was

| contention | n | he was first | included copies/intent p50 (max) | rounds p50 (max) | relays p50 | landed cu_price p50 / p90 | landed tip p50 | landed attempt | landed relay | txi gap p50 |
|---|---|---|---|---|---|---|---|---|---|---|
| uncontested (0 others) | 137 | 1.00 | 1 (46) | 1 (11) | 1 | 1303611 / 301615100 | 1100000 | {'2': 24, '1': 17, '11': 16, '10': 16, '4': 11, '0': 11, '25': 10, '3': 8} | {'node1': 29, 'jito': 25, 'none': 23, 'helius_sender': 14, 'bloom': 12, 'nozomi': 11, 'ste11': 7, 'J4cL8c22': 6} | 64 |
| 1 other | 148 | 0.82 | 1 (37) | 1 (9) | 1 | 10381330 / 690187162 | 1100000 | {'1': 22, '0': 18, '10': 14, '11': 13, '2': 13, '6': 12, '4': 11, '25': 10} | {'node1': 38, 'none': 27, 'jito': 25, 'helius_sender': 15, 'nozomi': 11, 'bloom': 11, 'LandXXx': 9, 'J4cL8c22': 5} | 97 |
| 2-3 others | 192 | 0.79 | 1 (37) | 1 (10) | 1 | 21922977 / 880124542 | 1100000 | {'2': 28, '1': 26, '0': 25, '6': 24, '4': 18, '10': 15, '25': 11, '19': 9} | {'node1': 51, 'none': 48, 'jito': 27, 'helius_sender': 22, 'nozomi': 15, 'bloom': 12, 'ste11': 5, 'Sp1x': 5} | 49 |
| 4+ others | 251 | 0.84 | 1 (40) | 1 (10) | 1 | 47362731 / 1698000434 | 1100000 | {'2': 57, '1': 53, '7': 22, '0': 21, '10': 20, '6': 17, '4': 16, '12': 14} | {'none': 67, 'node1': 60, 'jito': 37, 'helius_sender': 27, 'nozomi': 20, 'LandXXx': 13, 'J4cL8c22': 9, 'Sp1x': 6} | 60 |
| all placed | 728 | 0.85 | 1 (46) | 1 (11) | 1 | 13997164 / 968835782 | 1100000 | {'2': 122, '1': 118, '0': 75, '10': 65, '6': 56, '4': 56, '11': 43, '7': 41} | {'node1': 178, 'none': 165, 'jito': 114, 'helius_sender': 78, 'nozomi': 57, 'bloom': 40, 'LandXXx': 29, 'J4cL8c22': 23} | 64 |

Unmatched placed fills (signature not in decoded3): 0.

## Placed fills: priority fee of the landed copy by its attempt byte (is there a fee ladder across rounds?)

| attempt | n | cu_price p10 / p50 / p90 µlam/CU |
|---|---|---|
| 0 | 75 | 0 / 33357793 / 1049534038 |
| 1 | 118 | 0 / 37400102 / 737834020 |
| 2 | 122 | 0 / 41094982 / 743017125 |
| 3 | 29 | 0 / 2305670 / 346462984 |
| 4 | 56 | 0 / 4548967 / 1594446289 |
| 5 | 11 | 0 / 12778899 / 640188811 |
| 6 | 56 | 0 / 88210046 / 1657956866 |
| 7 | 41 | 0 / 40407477 / 1283122225 |
| 10 | 65 | 0 / 0 / 333821026 |
| 11 | 43 | 0 / 32596013 / 880124542 |
| 12 | 112 | 0 / 577804 / 1403344470 |

## Placed fills: which relay's copy was included, and what it carried

| relay (tip label; none = no tip at all) | n | cu_price p50 (p90) | tip p50 |
|---|---|---|---|
| node1 | 178 | 43956154 (655103110) | 1100000 |
| none | 165 | 564379511 (2352564418) | 0 |
| jito | 114 | 0 (0) | 103000000 |
| helius_sender | 78 | 0 (9307780) | 31240000 |
| nozomi | 57 | 587592 (153448958) | 1100000 |
| bloom | 40 | 1384408 (281157345) | 1100000 |
| LandXXx | 29 | 14888734 (714552587) | 1100000 |
| J4cL8c22 | 23 | 27163533 (814170578) | 1100000 |
| ste11 | 19 | 36868147 (618811881) | 1100000 |
| Sp1x | 17 | 45004500 (572060620) | 1100000 |
| DiTm | 8 | 41094982 (85197018) | 1100000 |
