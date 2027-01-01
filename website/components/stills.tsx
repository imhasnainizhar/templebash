import narrow from '../public/art/pieces/night-train-small.json';
import wide from '../public/art/pieces/night-train.json';

// The first frame as text: it is on screen before any script, and stays if the art cannot load.
export function Stills() {
  return (
    <>
      <pre className="wide" aria-hidden="true">
        {wide.lines.join('\n')}
      </pre>
      <pre className="narrow" aria-hidden="true">
        {narrow.lines.join('\n')}
      </pre>
    </>
  );
}
