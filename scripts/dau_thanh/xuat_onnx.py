# xuất sang ONNX, gộp chuẩn hóa vào lớp chập: xuat.py <m.npz> <ra.onnx>
import sys,numpy as np,onnx
from onnx import helper as h,numpy_helper as q,TensorProto as T
z=np.load(sys.argv[1]); I=[];N=[];x='anh'
def I_(n,a,k=np.float16):
    if k is np.float16:
        I.append(q.from_array(a.astype(k),n+'_16')); N.append(h.make_node('Cast',[n+'_16'],[n],to=T.FLOAT)); return n
    I.append(q.from_array(a,n)); return n
for i in range(4):
    s=1/np.sqrt(z[f's_v{i}']+1e-5)*z[f'p_g{i}']; w=(z[f'p_w{i}']*s).transpose(3,2,0,1); b=z[f'p_b{i}']-z[f's_m{i}']*s
    N.append(h.make_node('Conv',[x,I_(f'w{i}',w),I_(f'b{i}',b)],[f'c{i}'],pads=[1]*4)); N.append(h.make_node('Relu',[f'c{i}'],[f'r{i}'])); x=f'r{i}'
    if i<3: N.append(h.make_node('MaxPool',[x],[f'm{i}'],kernel_shape=[2,2],strides=[2,2])); x=f'm{i}'
N+=[h.make_node('GlobalMaxPool',[x],['ga']),h.make_node('GlobalAveragePool',[x],['gb']),h.make_node('Concat',['ga','gb'],['g'],axis=1),h.make_node('Flatten',['g'],['f']),
 h.make_node('Gemm',['f',I_('fw',z['p_f']),I_('fb',z['p_fb'])],['h1']),h.make_node('Relu',['h1'],['h2']),h.make_node('Gemm',['h2',I_('hw',z['p_h']),I_('hb',z['p_hb'])],['h3']),h.make_node('Softmax',['h3'],['thanh'],axis=1)]
g=h.make_graph(N,'dau_thanh',[h.make_tensor_value_info('anh',T.FLOAT,['n',1,40,160])],[h.make_tensor_value_info('thanh',T.FLOAT,['n',6])],I)
m=h.make_model(g,opset_imports=[h.make_opsetid('',17)],ir_version=8); m.doc_string='Truong Quoc Cuong, tu huan luyen'; onnx.checker.check_model(m); onnx.save(m,sys.argv[2])
