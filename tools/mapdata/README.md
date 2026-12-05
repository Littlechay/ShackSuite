# Map data builder

Builds the Logbook's offline map data (`clients/logbook/src/lib/map/data`): DXCC entity
outlines, US states, Canadian provinces, Australian states and Japanese prefectures, and CQ and
ITU zones.

```
npm install
npm run fetch        # downloads the pinned sources into ./sources
npm run build        # CTY=path/to/cty.csv to use a cty.csv you already have
```

`build.mjs` explains how Natural Earth's countries and provinces are regrouped into DXCC
entities. When a new entity appears, or an island lands in the wrong one, add a box or a
division to the tables at its top and build again; the build lists any land it couldn't place
and the entities left as dots.
