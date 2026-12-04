# Theme

`theme.css` holds every DESIGN.md token: Light in `:root`, Dark in `.dark`, the shadcn mapping, the
nine type sizes, radii, layout tokens and the bundled IBM Plex fonts. `preferences.ts` loads, saves
and applies the per-user theme. The tests here check the tokens against DESIGN.md, the WCAG
contrast pairs and the banned patterns in `web/src` (`guards.ts`). `lime.ts` lists lime's agreed
jobs for the lime guard and counts the lime fills in a rendered view (`web/README.md`).
