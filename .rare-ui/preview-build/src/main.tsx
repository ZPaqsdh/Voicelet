import { createRoot } from 'react-dom/client'
import { flushSync } from 'react-dom'

import {
    StreamingResponse,
    type StreamingResponseStatus,
    type StreamingTailLayers,
    type StreamingTextRange,
} from '../vendor/components/ui/streaming-response'
import './style.css'

/**
 * Voicelet 预览框 · 流式文字宿主
 * 渲染层直接用 Rare UI 原版 streaming-response 组件源码（见 vendor/，补丁点见 PATCHES.md）；
 * preview.html 的状态机只负责喂 props：文字、纠错范围、流式/定稿、是否瞬时、减少动效。
 */

export type PreviewStreamState = {
    text: string
    hot: readonly StreamingTextRange[]
    weak: readonly StreamingTextRange[]
    status: StreamingResponseStatus
    instant: boolean
    reduced: boolean
    showCaret: boolean
    tail: StreamingTailLayers
}

const INITIAL: PreviewStreamState = {
    text: '',
    hot: [],
    weak: [],
    status: 'streaming',
    instant: false,
    reduced: false,
    showCaret: true,
    // 末尾分层：最新 2 字高斯模糊、最新 3 字轻抖、最新 5 字加粗（其余旧字完全静止）
    tail: { blur: 2, jitter: 3, bold: 5 },
}

function PreviewStream(props: PreviewStreamState) {
    return (
        <StreamingResponse
            text={props.text}
            status={props.status}
            plain
            live
            instant={props.instant}
            reduced={props.reduced}
            showCaret={props.showCaret}
            tail={props.tail}
            hot={props.hot}
            weak={props.weak}
            actions={false}
            className="pv-stream"
        />
    )
}

export type PreviewStreamController = {
    set: (patch: Partial<PreviewStreamState>) => void
    get: () => PreviewStreamState
}

function mount(el: HTMLElement): PreviewStreamController {
    const root = createRoot(el)
    let state: PreviewStreamState = { ...INITIAL }
    const render = () => {
        flushSync(() => root.render(<PreviewStream {...state} />))
    }
    render()
    return {
        set(patch) {
            state = { ...state, ...patch }
            render()
        },
        get() {
            return state
        },
    }
}

;(window as unknown as { PVStream: { mount: typeof mount } }).PVStream = { mount }
