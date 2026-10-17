# Original INI skin fixtures

These bytes are copied unchanged from `E:/RIIR/TrafficMonitor` at fixed Lite commit
`930f17533d6098989ebad62f210aa97d75ef174b`:

- `legacy03`: `TrafficMonitor/skins/皮肤03/{skin.ini,background.bmp,background_l.bmp}`.
- `legacy11`: `TrafficMonitor/skins/皮肤11/{skin.ini,background.bmp,background_l.bmp}`.

The first exercises the original default layout and default Chinese font; the second
specifies two different sizes, hidden labels, a font, right/center alignment, and colors.
Synthetic optional BMP masks are generated only inside the private native test's temp
directory. No original resource is rewritten or converted.
# XML / PNG samples (ticket 26)

`xml_test/{skin.xml,background.png,background_l.png}` and
`png_default/{skin.ini,background.png,background_l.png}` are unchanged copies from
`TrafficMonitor/skins/xml_test` and `TrafficMonitor/skins/0默认皮肤` at the same pinned
original commit `930f17533d6098989ebad62f210aa97d75ef174b`.

`png_crop` is a synthetic crop regression: the 40×20 RGBA PNGs contain four
opaque vertical ten-pixel bands (red, green, blue, white). Its 20×20 large layout
must keep the central green/blue bands under the original FILL rule. It is not
an original skin and is never presented as an actual desktop or source fixture.

