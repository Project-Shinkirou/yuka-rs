import {AudioResampler} from 'corekit-resampler'
import {installMovie} from 'corekit-movie'
export function installYukaMovie(m, host) {
  installMovie(m, host, AudioResampler)
}
