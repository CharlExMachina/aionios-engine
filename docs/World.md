# What a world leaves to you

[aion.world](../pkg/world/world.blood) lights, shades and thins what a game draws. Nothing warns you about these.

- `draw_many` lends places that still hold what an earlier picture left there. Write every one of them.
- `move_many` believes the ball that you give it. A model outside the ball vanishes when the ball leaves the view. Give the form the size at which it is drawn, because the world does not see what the function makes of it.
- Draw the models of a form in the same order in every picture. In another order every shadow is cast again and TAA smears.
- Build a floor or a roof from parts of at most 60 metres. The sun shines through one triangle that is much longer. `ground` has no end, so put nothing under it.
- Leave a millimetre between flat things that lie on each other.
- A picture is ready soonest when its sides are powers of two. Every core then decodes a JPEG that went through `jpegtran -restart 1`.

These are its limits:

- The nearest 128 lamps in view shine, and the nearest 64 of them cast shadows. Light comes through walls from the others.
- Light does not take on the colour of the walls that it comes from. Only smooth things mirror their neighbours, and only with `style.mirror`.
- Glass casts no shadow and does not bend the light. Two panes that cross lie one in front of the other, and glass that moves lies in front of glass that stands.
- A form with `holes` is there or not at each point, and lets no light through.
- The shade in corners knows what the camera sees, and roofs. A wall outside the picture gives none.
- Clouds repeat every 12.8 kilometres and are made to be seen from below. Water and metal mirror the sky without them, darker under a closed sky.

The shapes of the clouds are grown. [aion.clouds](../pkg/clouds/main.blood) lets the air above a warm sea live for eighteen hours, with the winds and the moisture that ships and aircraft measured in the trade winds ([van Zanten and others, 2011](https://doi.org/10.1029/2011MS000056)), and writes the clouds that stand there at the end to [cumulus.blood](../pkg/world/cumulus.blood). `blood run --release aion.clouds.main` does it again in under an hour on eight cores.
