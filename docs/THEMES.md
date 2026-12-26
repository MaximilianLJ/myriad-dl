# Custom themes

Save a UTF-8 JSON file under 4 KB. In Settings, choose Import theme. Use dark or light for mode, an integer from 30 to 100 for opacity, and a boolean for transparency. Optional accent and background colors use six hexadecimal digits.

```json
{
  "mode": "dark",
  "opacity": 92,
  "transparent": true,
  "accent": "#8FD5FF",
  "background": "#162138"
}
```

The parser rejects unknown properties, CSS, scripts and invalid values. Delete imported theme removes the custom colors. Reset to default restores the dark palette and 80% background opacity. On Windows 11, transparency uses Acrylic blur. Disable transparency for a solid background.
