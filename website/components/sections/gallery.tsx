import smallStill from '../../public/art/pieces/lighthouse-small.json';
import wideStill from '../../public/art/pieces/lighthouse.json';
import { Section } from '../section.tsx';
import { GalleryStage } from './gallery-stage.tsx';
import styles from './gallery.module.css';

// The first frames as text: on screen before any script.
const STILL = { wide: wideStill.lines.join('\n'), small: smallStill.lines.join('\n') };

export function Gallery() {
  return (
    <Section
      id="gallery"
      title="Themes and moving art"
      line="Eight themes are built in, and /theme switches between them. 26 pieces of text art move."
    >
      <GalleryStage still={STILL} />
      <p className={styles.after}>
        Copy a theme, change its colors and share it as a file. Your own SVG, PNG, JPEG, WebP, GIF or BMP images become
        still text art.
      </p>
    </Section>
  );
}
