import file from '../../public/art/templates/control-room.json';
import { Section } from '../section.tsx';
import { TemplateBrowser } from './template-browser.tsx';

// The first template shown, drawn as text before any script.
function still(size: 'wide' | 'small') {
  const view = file.views.midnight[size];
  const text = view.rows.map((index) => file.table[index]?.[0] ?? '').join('\n');
  return { columns: view.columns, rows: view.rows.length, text };
}

export function Templates() {
  return (
    <Section
      id="templates"
      title="Start-screen templates"
      line="There are 28, each with a large, a wide, a medium and a small size. Change one by drag and drop, or build your own."
    >
      <TemplateBrowser first="control-room" still={{ wide: still('wide'), small: still('small') }} />
    </Section>
  );
}
