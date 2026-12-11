#include <d3d12.h>
#include <cstdio>
#pragma comment(lib, "d3d12.lib")

int main() {
    ID3D12Device* device = nullptr;
    HRESULT hr = D3D12CreateDevice(nullptr, D3D_FEATURE_LEVEL_11_0, IID_PPV_ARGS(&device));
    if (SUCCEEDED(hr)) {
        std::printf("device=ok\n");
        device->Release();
    } else {
        std::printf("device=fail hr=0x%08lx\n", hr);
    }
    return 0;
}
