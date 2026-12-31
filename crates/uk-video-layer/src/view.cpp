// One DirectComposition tree behind WebView2. All entry points run on the UI thread.
#define NOMINMAX
#include <windows.h>
#include <d3d11.h>
#include <dcomp.h>
#include <wrl/client.h>
#include <algorithm>
#include <memory>

using Microsoft::WRL::ComPtr;

struct Scene {
    HWND window;
    ComPtr<ID3D11Device> gpu;
    ComPtr<ID3D11DeviceContext> context;
    ComPtr<IDCompositionDevice> compositor;
    ComPtr<IDCompositionTarget> target;
    ComPtr<IDCompositionVisual> root;

    bool attach(HWND hwnd) {
        window = hwnd;
        for (auto driver : {D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP}) {
            if (SUCCEEDED(D3D11CreateDevice(nullptr, driver, nullptr, D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                    nullptr, 0, D3D11_SDK_VERSION, &gpu, nullptr, &context))) break;
        }
        ComPtr<IDXGIDevice> dxgi;
        return gpu && SUCCEEDED(gpu.As(&dxgi))
            && SUCCEEDED(DCompositionCreateDevice(dxgi.Get(), IID_PPV_ARGS(&compositor)))
            && SUCCEEDED(compositor->CreateTargetForHwnd(hwnd, FALSE, &target))
            && SUCCEEDED(compositor->CreateVisual(&root))
            && SUCCEEDED(target->SetRoot(root.Get())) && SUCCEEDED(compositor->Commit());
    }
};

struct View {
    std::shared_ptr<Scene> scene;
    ComPtr<IDCompositionVisual> visual;
    ComPtr<IDCompositionSurface> surface;
    int x = 0, y = 0, width = 0, height = 0;
    UINT w = 0, h = 0;

    bool place() {
        auto device = scene->compositor.Get();
        if (!surface || width <= 0 || height <= 0) {
            return SUCCEEDED(visual->SetContent(nullptr)) && SUCCEEDED(device->Commit());
        }
        float dpi = GetDpiForWindow(scene->window) / 96.f;
        float scale = dpi * std::min(float(width) / w, float(height) / h);
        D2D_MATRIX_3X2_F transform = {scale, 0, 0, scale,
            dpi * (x + width * .5f) - scale * w * .5f,
            dpi * (y + height * .5f) - scale * h * .5f};
        return SUCCEEDED(visual->SetTransform(transform)) && SUCCEEDED(visual->SetContent(surface.Get()))
            && SUCCEEDED(device->Commit());
    }
};

extern "C" View* uk_backing(HWND window) {
    auto scene = std::make_shared<Scene>();
    if (!scene->attach(window)) return nullptr;
    auto view = new View();
    view->scene = scene;
    return view;
}

extern "C" View* uk_picture(View* backing) {
    auto view = std::make_unique<View>();
    auto scene = view->scene = backing->scene;
    if (FAILED(scene->compositor->CreateVisual(&view->visual))
        || FAILED(scene->root->AddVisual(view->visual.Get(), TRUE, nullptr))) return nullptr;
    return view.release();
}

extern "C" void uk_remove(View* view) {
    if (!view) return;
    if (view->visual) view->scene->root->RemoveVisual(view->visual.Get());
    else view->scene->target->SetRoot(nullptr);
    view->scene->compositor->Commit();
    delete view;
}

extern "C" void uk_rect(View* view, int x, int y, int width, int height) {
    if (!view) return;
    view->x = x;
    view->y = y;
    view->width = width;
    view->height = height;
    view->place();
}

extern "C" bool uk_draw(View* view, const BYTE* bytes, size_t width, size_t height, size_t stride) {
    if (!view) return false;
    if (!bytes) {
        view->surface.Reset();
        return view->place();
    }
    if (width > 16384 || height > 16384 || stride > UINT_MAX) return false;
    auto scene = view->scene;
    if (!view->surface || width != view->w || height != view->h) {
        view->w = UINT(width);
        view->h = UINT(height);
        view->surface.Reset();
        if (FAILED(scene->compositor->CreateSurface(view->w, view->h, DXGI_FORMAT_B8G8R8A8_UNORM,
                DXGI_ALPHA_MODE_IGNORE, &view->surface))) return false;
    }
    // BeginDraw can return a tile in a larger texture. Write only our rectangle.
    POINT offset;
    ComPtr<IDXGISurface> tile;
    if (FAILED(view->surface->BeginDraw(nullptr, IID_PPV_ARGS(&tile), &offset))) return false;
    ComPtr<ID3D11Texture2D> texture;
    bool ok = SUCCEEDED(tile.As(&texture));
    if (ok) {
        D3D11_BOX box = {UINT(offset.x), UINT(offset.y), 0, UINT(offset.x) + view->w, UINT(offset.y) + view->h, 1};
        scene->context->UpdateSubresource(texture.Get(), 0, &box, bytes, UINT(stride), 0);
    }
    texture.Reset();
    tile.Reset();
    return SUCCEEDED(view->surface->EndDraw()) && ok && view->place();
}
