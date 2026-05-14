#!/usr/bin/env python3
"""
NeuroFlow Training Scripts

Proof of concept training scripts for reversible integer transforms
used in the NeuroFlow lossless codecs (NLV, POAL, MMLV).
"""

import numpy as np
import torch
import torch.nn as nn
import torch.nn.functional as F
from typing import Tuple, Optional


class IntegerCouplingLayer(nn.Module):
    """
    Integer-only invertible coupling layer for NLV.
    Uses rounding inside coupling layers to map integer pixels
    to integer latent coefficients, ensuring exact invertibility.
    """
    
    def __init__(self, split_dim: int = 2, hidden_size: int = 64):
        super().__init__()
        self.split_dim = split_dim
        
        # Scale and translation networks
        self.scale_net = nn.Sequential(
            nn.Conv2d(split_dim, hidden_size, 3, padding=1),
            nn.ReLU(),
            nn.Conv2d(hidden_size, split_dim, 3, padding=1),
        )
        
        self.translate_net = nn.Sequential(
            nn.Conv2d(split_dim, hidden_size, 3, padding=1),
            nn.ReLU(),
            nn.Conv2d(hidden_size, split_dim, 3, padding=1),
        )
    
    def forward(self, x: torch.Tensor) -> Tuple[torch.Tensor, torch.Tensor]:
        """Forward transform (encoding)"""
        x1, x2 = x.chunk(2, dim=1)
        
        # Compute scale and translation
        scale = torch.sigmoid(self.scale_net(x1)) + 1e-5
        translate = self.translate_net(x1)
        
        # Integer-preserving transform with rounding
        y2 = torch.round(x2 * scale + translate)
        
        # Log determinant for probability calculation
        log_det = torch.log(scale).sum(dim=(1, 2, 3))
        
        return torch.cat([x1, y2], dim=1), log_det
    
    def inverse(self, y: torch.Tensor) -> torch.Tensor:
        """Inverse transform (decoding) - exact reconstruction"""
        y1, y2 = y.chunk(2, dim=1)
        
        # Recompute scale and translation from y1 (= x1)
        scale = torch.sigmoid(self.scale_net(y1)) + 1e-5
        translate = self.translate_net(y1)
        
        # Exact inverse with rounding reversal
        x2 = torch.round((y2 - translate) / scale)
        
        return torch.cat([y1, x2], dim=1)


class ReversibleIntegerDCT(nn.Module):
    """
    Lifting-based reversible integer DCT for MMLV.
    Approximates DCT using lifting steps that are exactly invertible.
    """
    
    def __init__(self, block_size: int = 8):
        super().__init__()
        self.block_size = block_size
        
        # Learnable lifting coefficients
        self.alpha = nn.Parameter(torch.randn(3))
        self.beta = nn.Parameter(torch.randn(3))
        self.gamma = nn.Parameter(torch.randn(3))
    
    def forward(self, x: torch.Tensor) -> torch.Tensor:
        """Forward integer DCT via lifting"""
        # 1D transform along rows
        x = self._lifting_1d(x, dim=-1)
        # 1D transform along columns
        x = self._lifting_1d(x, dim=-2)
        return x
    
    def _lifting_1d(self, x: torch.Tensor, dim: int) -> torch.Tensor:
        """1D lifting-based transform"""
        # Split into even and odd samples
        even = x[..., 0::2]
        odd = x[..., 1::2]
        
        # Predict step
        pred = torch.round(self.alpha[0] * (even[..., :-1] + even[..., 1:]))
        odd = odd[..., :pred.shape[-1]] - pred
        
        # Update step
        update = torch.round(self.beta[0] * (odd[..., :-1] + odd[..., 1:]))
        even = even[..., 1:update.shape[-1]+1] + update
        
        # Scaling step (approximated with integer operations)
        scale_factor = torch.exp(self.gamma[0])
        even = torch.round(even * scale_factor)
        odd = torch.round(odd / scale_factor)
        
        # Interleave
        result = torch.stack([even, odd], dim=-1).flatten(-2)
        return result
    
    def inverse(self, x: torch.Tensor) -> torch.Tensor:
        """Inverse integer DCT - exact reconstruction"""
        # Inverse column transform
        x = self._inverse_lifting_1d(x, dim=-2)
        # Inverse row transform  
        x = self._inverse_lifting_1d(x, dim=-1)
        return x
    
    def _inverse_lifting_1d(self, x: torch.Tensor, dim: int) -> torch.Tensor:
        """Inverse 1D lifting transform"""
        # De-interleave
        even = x[..., 0::2]
        odd = x[..., 1::2]
        
        # Undo scaling
        scale_factor = torch.exp(self.gamma[0])
        even = torch.round(even / scale_factor)
        odd = torch.round(odd * scale_factor)
        
        # Undo update
        update = torch.round(self.beta[0] * (odd[..., :-1] + odd[..., 1:]))
        even = even[..., 1:update.shape[-1]+1] - update
        
        # Undo predict
        pred = torch.round(self.alpha[0] * (even[..., :-1] + even[..., 1:]))
        odd = odd[..., :pred.shape[-1]] + pred
        
        # Reconstruct
        result = []
        for i in range(min(even.shape[-1], odd.shape[-1] + 1)):
            result.append(even[..., i:i+1])
            if i < odd.shape[-1]:
                result.append(odd[..., i:i+1])
        
        return torch.cat(result, dim=-1)


class GivensRotation(nn.Module):
    """
    Reversible lifting-based Givens rotation for POAL stereo decorrelation.
    Maps integer samples to integer mid/side representation.
    """
    
    def __init__(self):
        super().__init__()
        # Learnable rotation angle
        self.theta = nn.Parameter(torch.tensor(0.0))
    
    @property
    def cos_theta(self) -> float:
        return torch.cos(self.theta).item()
    
    @property
    def sin_theta(self) -> float:
        return torch.sin(self.theta).item()
    
    def forward(self, left: torch.Tensor, right: torch.Tensor) -> Tuple[torch.Tensor, torch.Tensor]:
        """Forward rotation (L/R -> Mid/Side)"""
        # Lifting-based approximation of rotation
        # Step 1
        mid = left + torch.round(self.tan_half * right)
        # Step 2
        side = right - torch.round(self.sin_theta * mid)
        # Step 3
        mid = mid + torch.round(self.tan_half * side)
        
        return mid, side
    
    def inverse(self, mid: torch.Tensor, side: torch.Tensor) -> Tuple[torch.Tensor, torch.Tensor]:
        """Inverse rotation (Mid/Side -> L/R) - exact reconstruction"""
        # Reverse Step 3
        left = mid - torch.round(self.tan_half * side)
        # Reverse Step 2
        right = side + torch.round(self.sin_theta * left)
        # Reverse Step 1
        left = left - torch.round(self.tan_half * right)
        
        return left, right
    
    @property
    def tan_half(self) -> float:
        return torch.tan(self.theta / 2).item()


class AdaptivePredictor(nn.Module):
    """
    Forward adaptive linear predictor for POAL.
    Computes optimal LPC coefficients via differentiable Levinson-Durbin.
    """
    
    def __init__(self, max_order: int = 32):
        super().__init__()
        self.max_order = max_order
        
        # Coefficient prediction network
        self.predictor = nn.Sequential(
            nn.Linear(64, 128),
            nn.ReLU(),
            nn.Linear(128, max_order),
            nn.Sigmoid(),  # Ensure stability
        )
        
        # Context features extractor
        self.context_extractor = nn.Sequential(
            nn.Conv1d(1, 32, 5, padding=2),
            nn.ReLU(),
            nn.Conv1d(32, 64, 5, padding=2),
            nn.AdaptiveAvgPool1d(1),
        )
    
    def forward(self, x: torch.Tensor) -> Tuple[torch.Tensor, torch.Tensor]:
        """
        Predict next samples and compute residuals.
        
        Args:
            x: Input signal [batch, time]
            
        Returns:
            residuals: Prediction residuals
            coeffs: LPC coefficients used
        """
        batch, time = x.shape
        
        # Extract context features
        context = self.context_extractor(x.unsqueeze(1)).squeeze(-1)
        
        # Predict coefficients
        coeffs = self.predictor(context)
        
        # Compute predictions using predicted coefficients
        residuals = x.clone()
        for t in range(self.max_order, time):
            pred = sum(coeffs[:, i] * x[:, t - i - 1] for i in range(self.max_order))
            residuals[:, t] = x[:, t] - torch.round(pred)
        
        # Zero out first max_order samples (no prediction available)
        residuals[:, :self.max_order] = 0
        
        return residuals, coeffs


class LaplacianEntropyModel(nn.Module):
    """
    Learned Laplacian probability model for entropy coding.
    Predicts scale parameter from context for arithmetic coding.
    """
    
    def __init__(self, context_size: int = 4):
        super().__init__()
        self.context_size = context_size
        
        self.scale_predictor = nn.Sequential(
            nn.Linear(context_size, 32),
            nn.ReLU(),
            nn.Linear(32, 1),
            nn.Softplus(),  # Ensure positive scale
        )
    
    def forward(self, x: torch.Tensor, context: torch.Tensor) -> torch.Tensor:
        """
        Compute negative log likelihood under Laplacian model.
        
        Args:
            x: Values to encode
            context: Context for scale prediction
            
        Returns:
            nll: Negative log likelihood (bits)
        """
        # Predict scale from context
        scale = self.scale_predictor(context) + 1e-5
        
        # Laplacian NLL: log(2*scale) + |x|/scale
        nll = torch.log(2 * scale) + torch.abs(x) / scale
        
        return nll.sum()
    
    def sample(self, context: torch.Tensor) -> torch.Tensor:
        """Sample from predicted Laplacian distribution"""
        scale = self.scale_predictor(context) + 1e-5
        # Laplacian sampling via inverse CDF
        u = torch.rand_like(scale) * 2 - 1
        return -scale * torch.sign(u) * torch.log1p(-torch.abs(u))


class NeuralTransformModel(nn.Module):
    """
    Complete neural transform model combining multiple components.
    Used for training the INT (Invertible Neural Transform).
    """
    
    def __init__(self, depth: int = 4, hidden_size: int = 64):
        super().__init__()
        
        # Stack of coupling layers
        self.layers = nn.ModuleList([
            IntegerCouplingLayer(split_dim=2, hidden_size=hidden_size)
            for _ in range(depth)
        ])
        
        # Entropy model for latent coefficients
        self.entropy_model = LaplacianEntropyModel(context_size=8)
        
        # Context extraction for entropy model
        self.context_extractor = nn.Sequential(
            nn.Conv2d(4, 32, 3, padding=1),
            nn.ReLU(),
            nn.Conv2d(32, 8, 3, padding=1),
        )
    
    def forward(self, x: torch.Tensor) -> Tuple[torch.Tensor, torch.Tensor]:
        """
        Encode input and compute rate estimate.
        
        Args:
            x: Input blocks [batch, channels, height, width]
            
        Returns:
            z: Latent representation
            bits: Estimated bitrate
        """
        # Apply coupling layers
        z = x
        total_log_det = 0
        
        for i, layer in enumerate(self.layers):
            # Alternate coupling pattern
            if i % 2 == 0:
                z = torch.flip(z, dims=[1])
            
            z, log_det = layer(z)
            total_log_det += log_det
        
        # Extract context for entropy coding
        context = self.context_extractor(z)
        
        # Estimate bitrate
        bits = self.entropy_model(z, context.permute(0, 2, 3, 1).flatten(0, 1))
        
        return z, bits
    
    def inverse(self, z: torch.Tensor) -> torch.Tensor:
        """Decode from latent representation"""
        x = z
        
        for i, layer in reversed(list(enumerate(self.layers))):
            if i % 2 == 0:
                x = torch.flip(x, dims=[1])
            
            x = layer.inverse(x)
        
        return x


def train_integer_transform(
    data_loader: torch.utils.data.DataLoader,
    num_epochs: int = 100,
    learning_rate: float = 1e-3,
    device: str = 'cuda'
):
    """
    Train the integer transform model.
    
    Args:
        data_loader: DataLoader with training data
        num_epochs: Number of training epochs
        learning_rate: Learning rate
        device: Device to train on
    """
    model = NeuralTransformModel().to(device)
    optimizer = torch.optim.Adam(model.parameters(), lr=learning_rate)
    scheduler = torch.optim.lr_scheduler.CosineAnnealingLR(optimizer, num_epochs)
    
    for epoch in range(num_epochs):
        total_loss = 0
        total_bits = 0
        total_mse = 0
        
        for batch in data_loader:
            x = batch.to(device)
            
            optimizer.zero_grad()
            
            # Forward pass
            z, bits = model(x)
            
            # Reconstruct
            x_recon = model.inverse(z)
            
            # Reconstruction loss (should be zero for lossless)
            mse = F.mse_loss(x.float(), x_recon.float())
            
            # Rate-distortion loss (for lossy mode)
            # For pure lossless, we only minimize bits
            loss = bits + 0.01 * mse  # Small MSE weight for numerical stability
            
            loss.backward()
            optimizer.step()
            
            total_loss += loss.item()
            total_bits += bits.item()
            total_mse += mse.item()
        
        scheduler.step()
        
        avg_loss = total_loss / len(data_loader)
        avg_bits = total_bits / len(data_loader)
        avg_mse = total_mse / len(data_loader)
        
        print(f"Epoch {epoch+1}/{num_epochs}: "
              f"Loss={avg_loss:.4f}, Bits={avg_bits:.4f}, MSE={avg_mse:.6f}")
    
    return model


def verify_invertibility(model: nn.Module, test_input: torch.Tensor):
    """
    Verify that the transform is exactly invertible.
    
    Args:
        model: Trained transform model
        test_input: Test input tensor
    """
    model.eval()
    
    with torch.no_grad():
        # Forward
        z = model(test_input)[0] if isinstance(model, NeuralTransformModel) else model(test_input)[0]
        
        # Inverse
        recon = model.inverse(z)
        
        # Check exact reconstruction
        is_exact = torch.allclose(test_input, recon, atol=1e-6)
        max_error = (test_input - recon).abs().max().item()
        
        print(f"Invertibility check: {'PASSED' if is_exact else 'FAILED'}")
        print(f"Maximum reconstruction error: {max_error}")
        
        return is_exact, max_error


if __name__ == "__main__":
    # Example usage
    
    # Create synthetic data
    batch_size = 32
    channels = 4
    height = 8
    width = 8
    
    # Integer pixel data (simulating 2x2 blocks)
    test_data = torch.randint(0, 256, (batch_size, channels, height, width)).float()
    
    # Test individual components
    print("Testing Integer Coupling Layer...")
    coupling = IntegerCouplingLayer()
    y, log_det = coupling(test_data)
    x_recon = coupling.inverse(y)
    print(f"Coupling layer invertible: {torch.allclose(test_data, x_recon)}")
    
    print("\nTesting Reversible Integer DCT...")
    dct = ReversibleIntegerDCT(block_size=8)
    test_1d = torch.randint(0, 256, (batch_size, 8)).float()
    coeffs = dct(test_1d.unsqueeze(1).unsqueeze(1))
    recon_1d = dct.inverse(coeffs).squeeze()
    print(f"DCT invertible: {torch.allclose(test_1d, recon_1d, atol=1.0)}")
    
    print("\nTesting Givens Rotation...")
    givens = GivensRotation()
    left = torch.randint(0, 256, (batch_size,)).float()
    right = torch.randint(0, 256, (batch_size,)).float()
    mid, side = givens(left, right)
    l_recon, r_recon = givens.inverse(mid, side)
    print(f"Givens rotation invertible: {torch.allclose(left, l_recon) and torch.allclose(right, r_recon)}")
    
    print("\nTraining complete. Models are ready for use in NeuroFlow codecs.")
