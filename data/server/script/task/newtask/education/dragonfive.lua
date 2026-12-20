-- 新任务系统教学任务主要NPC  （\游戏运行资源\script\global\dragonfive.lua）
-- 下一步进行到新手村武师处		 (\游戏运行资源\script\global\各派接引弟子\轻功_武师模版.lua)
-- BY：XIAOYANG（2004-11-29）

Include("\\script\\task\\newtask\\newtask_head.lua")
Include("\\script\\task\\newtask\\branch\\branch_head.lua")
Include("\\script\\task\\newtask\\master\\newtaskprize.lua")
Include("\\script\\task\\newtask\\education_setnpcpos.lua")
Include("\\script\\task\\partner\\master\\partner_mastertask.lua")
---------------------------------龙五对话-------------------------------------

function Uworld1000_word()
	Say("Loạn thế phong vân, binh khởi tứ phương, ta có vài nhiệm vụ phải nhờ ngươi giúp",5,"Ta đến nhận nhiệm vụ Sơ nhập/iwantdotask","Ta muốn bỏ nhiệm vụ sơ nhập/iwantkilltask","Ta đến làm nhiệm vụ Chính tuyến cấp 20 trở lên/iwantgetmastertask","Ta đến xem giới thiệu về nhiệm vụ /iwantseetask","Sau này hãy nói/no")
end

function iwantdotask()
	Uworld1000 = nt_getTask(1000)
	Uworld1001 = nt_getTask(1001)
	Uworld1002 = nt_getTask(1002)
	Uworld1003 = nt_getTask(1003)
	Uworld1014 = nt_getTask(1014)
	local name = GetName()
	if ( Uworld1000 == 0 ) and ( GetLevel() <= 1 ) then --等级小于1而且第一次登陆游戏，这里还需修改。
		Say("Chào mừng bạn đến với thế giới Võ Lâm Truyền Kỳ. Bạn có muốn tìm hiểu kiến thức sơ lược không? Những kiến thức này có thể giúp bạn để sinh tồn trong thế giới này.",2,"Tốt quá! Ta muốn còn không được./Uworld1000_goon","Thôi khỏi! Ông thì biết cái gì /Uworld1000_no")
	elseif ( GetLevel() > 1 ) and ( Uworld1000 == 0 ) then --等级大于1，没有做过教学任务的玩家
		Say("Hoan nghênh ngươi đến thôn,  có muốn học vài điều để tồn tại trong giang hồ không?",2,"Học chứ!/Uworld1000_goon","Thôi sau này hãy nói./Uworld1000_no")
	elseif ( Uworld1000 == 40 ) or ( Uworld1000 == 50 ) then 
		nt_setTask(1000,50) --环节3start
		Talk (9,"Uworld1000_good2",name.."<#>: Long thủ lĩnh, Ta đã tìm Võ sư học võ xong.","Nhanh thế à?",name.."<#>: Ta đã thăng cấp rồi.","Thế tốt, nhấn C mở giao diện thuộc tính, thấy thanh sáng sức mạnh, thân pháp, nội công, ngoại công.",name.."<#>: Thấy rồi.","Sức mạnh ảnh hưởng đến sử dụng vũ khí và khả năng công kích ngoại công. Mỗi lần tăng 5 điểm sức mạnh tấn công cơ bản tăng 1 điểm?thân pháp ảnh hưởng đến việc tấn công cơ bản ngoại công.mỗi lần tăng 5 điểm thân pháp tấn công cơ bản tăng 1 điểm. Đồng thời thân pháp cũng ảnh hưởng đến khả năng né tránh của nhân vật. mỗi lần tăng 1 điểm thân pháp, Kim Mộc Thủy Hỏa Thổ Thổ phân biệt tăng 4 điểm sinh lực.",name.."<#>: Sao phức tạp thế?","Ta đã sớm bảo ngươi nhớ nhấn F12 xem thư ta gửi cho ngươi, có gì không hiểu nhấn F1 xem Cẩm nang.",name.."<#>: ừ, thế thì tiện lợi hơn.")
	elseif (( Uworld1000 == 60 ) or ( Uworld1000 == 70 )) and ( GetLevel() >= 3 ) then
		nt_setTask(1000,70) --环节4start
		Talk (5,"Uworld1000_high4",name.."<#>: Long thủ lĩnh, ta tự thấy mình có tiến bộ.","Tiến bộ? Ngươi ra ngoài chỉ là làm mồi cho người ta thôi.",name.."<#>:......","Chiến tranh triền miên, hiểm nguy khó lường! Nếu gặp khó khăn hãy tìm các thương nhân như chủ dược điếm, thợ rèn, chủ tạp hóa để học ít kinh nghiệm.",name.."<#>:......")	
	elseif ( Uworld1000 == 140 ) or (Uworld1000 == 150 ) then
		nt_setTask(1000,150) --环节8start
		Talk (5,"Uworld1000_high8","Thế nào, học được không ít phải không.",name.."<#>: Cũng tạm.","Bây giờ hãy đi uống nước, lên <color=red>cấp 5<color> đến tìm ta, thứ cần học còn nhiều lắm, mọi người đều thế cả.",name.."<#>:  Hiểu rồi.","Được rồi, bây giờ nếu không mệt, có thể đi tìm Võ sư học khinh công, không học cũng không sao.")
	elseif (( Uworld1000 == 160 ) or ( Uworld1000 == 170 )) and ( GetLevel() >= 5 ) then
		nt_setTask(1000,170) --环节9start
		Talk (9,"Uworld1000_good3","Về rồi à? Gần đây mỗi lúc trăng tròn ban đêm thường có ác lang, ngươi ra ngoài luyện công nên cần thận.",name.."<#>: Một hai con Sói thì có đáng gì?","Chẳng đáng gì? Ngươi có giỏi thì đi giết một ngàn con về đây.",name.."<#>:? Muốn làm khó ta sao?","Hừ! Nên khiêm tốn 1 chút! Ngươi dễ dàng tự mãn như thế sao ra giang hồ được!",name.."<#>:...... Hiểu rồi.","Ngươi nếu không tin có thể đi hỏi người khác xem. ",name.."<#>: Làm sao hỏi?","ấn phím (Enter) (nhớ chọn tần số tán gẫu) sau đó trực tiếp nhập vào lời ngươi cần nói rồi lại nhấn (Enter ) để gửi đi")
	elseif (( Uworld1000 == 200 ) or ( Uworld1000 == 210 )) then
		nt_setTask(1000,210) --环节11start
		Talk (5,"Uworld1000_high10","Thế nào?",name.."<#>: Là ta sai!","Được rồi! Ngươi có thể lãnh ngộ, chứng tỏ tư chất không tệ! Ngươi có thể luyện tập thêm, không lâu sau ta sẽ cho ngươi biết một quyết định quan trọng.",name.."<#>: Là quyết định gì?","Đợi <color=red>cấp 10<color> rồi hẵng nói,  trong thôn có vị Dã Tẩu,  ông ta có vài nhiệm vụ nhỏ cho ngươi,  nếu hoàn thành không những được điểm kinh nghiệm mà còn nhận được vật phẩm đặc biệt.")
	elseif (( Uworld1000 == 220 ) or ( Uworld1000 == 230 )) and ( GetLevel() >= 10 ) then --新手村教育任务结束
		nt_setTask(1000,230) --环节12start
		Talk (7,"Uworld1000_high11","Nhanh thế à? Mới đây thôi đã học mọi thứ ở ta.",name.."<#>: Học xong rồi?","Chớ vội mừng, ngươi chỉ mới đủ tư cách gia nhập Thập đại môn phái trong Võ lâm.",name.."<#>: Thập đại môn phái là gì?","Không thấy Đệ tử các phái trong thôn sao? Kết cục Tống Kim khó đoán, giang hồ hiểm ác, các môn phái đều chiêu mộ thêm đệ tử để tăng thêm thế lực. Người trong giang hồ thân bất do kỷ, con đường của ngươi tự quyết định lấy.",name.."<#>: Long......Ngũ, ông còn gì căn dặn gì nữa không?.","Đường xa hiểm trở, nên tự bảo trọng. Đi tìm Đệ tử tiếp dẫn Nhập môn đi. Nhập môn xong, tìm npc giúp đỡ là có thể tìm ta, nhớ phải liên lạc với ta, ta có chút chuyện? Muốn giao cho ngươi. Khi không rõ gì về nhiệm vụ nhấn F12, về thao tác nhấn F1.")
	elseif ( Uworld1000 == 260 ) or (Uworld1000 == 270 ) then
		nt_setTask(1000,270) --环节14start(1)
		Talk (3,"Uworld1000_good","Ta nghiêm khắc với ngươi vì thấy ngươi có tư chất, hy vọng sẽ không phụ lòng ta, võ công chia làm nội công và ngoại công. Thuộc tính cũngchia làm hệ nội công và hệ ngoại công.Lúc ngươi luyện võ công nên xem rõ.",name.."<#>: Nội công và ngoại công khác nhau ở đâu?","Trên vũ khí có các thuộc tính hỗ trợ có thể tăng thêm võ công của ngươi. Nếu ngươi theo nội công thì có nội băng, nội thủy, nội độc. Sau khi các thuộc tính của vũ khí được đã kích hoạt thì có thể tăng thêm. Ngoại băng, ngoại hỏa không giúp gì ngươi. Và ngược lại!",name.."<#>:  A! Thì ra là thế.")	
	elseif (( Uworld1000 == 280 ) or ( Uworld1000 == 290) ) and ( GetLevel() >= 20 ) then
		nt_setTask(1000,290) --环节15start
		Talk (5,"Uworld1000_high13","Tại sao lại đến, tại sao lại đến?",name.."<#>:......Ngũ Gia, lâu ngày không gặp, ông đã già nhiều rồi.","Kim Cẩu mấy ngày trước đi qua đây, Bà chủ tiệm tạp hóa bị......",name.."<#>: Ngũ Gia!","Thôi rồi, uổng công ta phí nhiều công sức, đến cuối cùng cũng đánh không lại Kim Cẩu, ta đã già rồi, thế giới này là của tuổi trẻ các ngươi.")
	elseif ( Uworld1000 >= 10) and ( Uworld1000 <= 440 ) then
		Talk (1,"","Phiêu bạt giang hồ rất cực khổ, ngươi nên tự luyện tập thêm. Có gì không hiểu nhấn<color=red>F12<color>, xem thư nhiệm vụ.")
	elseif ( Uworld1000 == 1000 ) then
		Talk(1,"","Giang hồ hiểm ác, mọi chuyện ngươi nên cẩn thận. Sau này ta không thể lo cho ngươi, hãy bảo trọng!")
	end
end

function iwantkilltask()
	Uworld1000 = nt_getTask(1000)
	Uworld1067 = nt_getTask(1067)
	local name = GetName()
	if ( Uworld1000 ~= 0 ) and ( Uworld1000 ~= 1000 ) then
		if ( Uworld1067 ~= 10 ) then
			education_changewuxing()
		end
		nt_setTask(1000,1000)
		Msg2Player("Bạn đã xóa bỏ nhiệm vụ sơ nhập. Trên giao diện nhiệm vụ sẽ hiển thị những nhiệm vụ đã hoàn thành, nếu bạn chưa nhận nhiệm vụ có thể đến đối thoại với Long Ngũ. Sau này bạn sẽ không thể làm nhiệm vụ sơ nhập nữa!")
	elseif ( Uworld1000 == 1000 ) then
		Talk(1,"","Ngươi đã hoàn thành nhiệm vụ Sơ nhập, không cần làm nữa.")
	else
		Talk(1,"","Ngươi chưa nhận nhiệm vụ Sơ nhập!")
	end
end

function iwantgetmastertask()
	Uworld1000 = nt_getTask(1000)
	Uworld1001 = nt_getTask(1001)
	Uworld1002 = nt_getTask(1002)
	Uworld1003 = nt_getTask(1003)
	Uworld1014 = nt_getTask(1014)
	local name = GetName()
	if ( Uworld1001 == 320 ) then
		Talk(1,"Uworld1000_zhenghigh1000","Nhiệm vụ khó khăn của Mạc Sầu giao, không phải ai cũng làm được! Long mỗ tự hào về ngươi!")
	elseif ( Uworld1002 == 310 ) then
		Talk(1,"Uworld1000_zhonghigh1000","Sát thủ xuất thân từ Lâm Uyên Nhai đều là cao thủ tuyệt thế! Ngươi hãy đến đó để rèn luyện đi!")
	elseif ( Uworld1003 == 430 ) then
		Talk(1,"Uworld1000_xiepai1000","Có chút quà này tặng ngươi!")
	elseif  (GetLevel() >= 20 ) then -- 等级大于20的玩家
		Say("Ngươi trên giang hồ đã có chút căn cơ, có muốn nhận vài nhiệm vụ không?",2,"Ta muốn làm nhiệm vụ cấp 20 trở lên/Uworld1000_more","Ta chỉ đến chơi /Uworld1000_no")
	elseif ( GetLevel() < 20 ) then
		Talk(1,"","Đẳng cấp của ngươi chưa đạt yêu cầu, đợi cấp 20 hãy quay lại.")
	elseif ( GetLastFactionNumber() == -1 ) then
		Talk(1,"","Xin lỗi! Bạn chưa gia nhập môn phái, những nhiệm vụ này không thích hợp!")
	end
end

function iwantseetask()
	Describe(DescLink_LongWu.."<#>:  Hệ thống nhiệm vụ mới chia thành<color=red> sơ nhập, chính tuyến và phụ tuyến<color>.<color=red>Nhiệm vụ sơ nhập<color>: tất cả người chơi đều có thể tiếp nhận, muc đích để giới thiệu những đặc sắc và thao tác trong Võ Lâm Truyền Kỳ. Có thể bỏ <color=red> nhiệm vụ sơ nhập<color>, nhưng sau này sẽ không thể làm được.<color=red> Nhiệm vụ chủ tuyến<color>:  từ<color=red> cấp 20<color> đến<color=red> cấp 60<color>, mỗi<color=red> 10 cấp<color> có một nhiệm vụ, gồm 3 phe: <color=red>Chính phái, Trung lập, Tà phái<color> Phải nhập môn mới có thể tiếp nhận nhiệm vụ. Sau khi hoàn thành sẽ nhận được Trang bị Hoàng Kim và điểm kinh nghiệm. <color=red> Nhiệm vụ phụ tuyến<color> phải tiếp nhận nhiệm vụ tương ứng với đẳng cấp mới có thể hoàn thành, nếu bạn muốn tiếp nhận nhiệm vụ phụ tuyến từ cấp 30 đến 39, bạn phải tiếp nhận  nhiệm vụ chủ tuyến Tà phái cấp 30 trước. Khi đang làm nhiệm vụ sơ nhập không thể tiếp nhận nhiệm vụ phụ tuyến. Giải thưởng của các nhiệm vụ rất phong phú, hy vọng bạn có thể đắm mình và thưởng"
	.."<color=red> Nếu người chơi mới bước vào thế giới của trò chơi, chúng ta sẽ cho một người bạn đồng hành cùng bạn phiêu bạt giang hồ. Chỉ cần nhấn'ta muốn làm nhiệm vụ cùng bạn đồng hành' là có thể chọn bạn đồng hành.<color>",1,"Kết thúc đối thoại/no")
end

function Uworld1000_goon()
	Talk (1,"Uworld1000_title","Chúng ta bắt đầu học. Nói trước, đã vào thôn xem như người một nhà, nếu thấy ta nghiêm khắc thì thôi vậy! Trước khi bắt đầu ngươi có thể chọn một người bạn đồng hành cùng phiêu bạt giang hồ. Hãy nhấn vào dòng 'Ta muốn làm nhiệm vụ đồng hành'.")
end


function Uworld1000_more() --此处为20级任务的入口之一
	Uworld1001 = nt_getTask(1001)
	Uworld1002 = nt_getTask(1002)
	Uworld1003 = nt_getTask(1003)
	Uworld183 = nt_getTask(183)
	Uworld186 = nt_getTask(186)
	Uworld189 = nt_getTask(189)
	if (( Uworld1001 < 10 ) or ( Uworld1002 < 10 ) or ( Uworld1003 < 10 ))  and ( GetLastFactionNumber() ~= -1 ) then
	Say("Ngươi muốn làm nhiệm vụ phe nào?",4,"Phe Chính/Uworld1000_camp1","Phe Trung lập/Uworld1000_camp2","Phe Tà phái/Uworld1000_camp3","Để ta nghĩ lại!/Uworld1000_no")
	elseif ( HaveCommonItem(6,1,131) > 0 ) then
		Talk(1,"","Chẳng phải ngươi đã nhận được túi thư của ta à, mau mở ra xem.")
	elseif ( GetLastFactionNumber() == -1 ) then
		Talk(1,"","Ngươi chưa nhập môn phái nào,không thể tiếp nhận nhiệm vụ.")
	else
		Talk(1,"","Bằng hữu, sau này ngươi phải tự bảo trọng.")
	end
end

function Uworld1000_camp1()
	Uworld1001= nt_getTask(1001)
	Uworld183 = nt_getTask(183)
  	if ( Uworld1001 < 10 ) then
	  	AddItem(6,1,131,0,0,0)
	  	nt_setTask(183,10)
	  	Msg2Player("Nhận được một túi thư của Long Ngũ.")
	else 
		Talk(1,"","Ngươi chẳng phải đang làm nhiệm vụ phe Chính sao? Tại sao còn muốn làm nữa.")
	end
end

function Uworld1000_camp2()
	Uworld186 = nt_getTask(186)
	Uworld1002 = nt_getTask(1002)
	if ( Uworld1002 < 10 ) then
  	AddItem(6,1,131,0,0,0)
  	nt_setTask(186,10)
  	Msg2Player("Nhận được một túi thư của Long Ngũ.")
  else 
		Talk(1,"","Chẳng phải ngươi đang làm nhiệm vụ Phe Trung lập sao?")
	end
end

function Uworld1000_camp3()
	Uworld189 = nt_getTask(189)
	Uworld1003 = nt_getTask(1003)
	if ( Uworld1003 < 10 ) then
	  	AddItem(6,1,131,0,0,0)
	  	nt_setTask(189,10)
	  	Msg2Player("Nhận được một túi thư của Long Ngũ.")
  	else 
		Talk(1,"","Chẳng phải ngươi đã tiếp nhận nhiệm vụ Phe Tà phái sao? Tại sao muốn làm nữa.")
	end
end

function Uworld1000_no()
	Talk (1,"","Khi nào gặp nguy hiểm hãy nhấn F1, xem Cẩm nang có thể giúp được bạn.")
end

function Uworld1000_title()
	local name = GetName()  
	Talk (4,"Uworld1000_and","Hoan nghênh ngươi đến đây, ta là trưởng thôn. Bây giờ bên ngoài rất hỗn loạn. Bọn giặc Kim dã man giết người không chớp mắt, xa xa có thể nghe thấy tiếng vó ngựa, tiếng gươm đao loảng xoảng. Ban đêm mây mù xám xịt, khói lửa khắp nơi, lòng dân hoảng loạn. Ngươi đi đường nhất định phải cẩn thận",name.."<#>:  Ta mới đến nên có nhiều việc không hiểu, xin đại ca chỉ dạy!","Trong thôn vừa mở lớp dạy những người trẻ tuổi như người, học một ít cũng là tốt vì ngươi có thể mất mạng bất cứ lúc nào","Cho dù thế nào cũng phải cố giữ lấy tính mạng",name.."<#>:  à ta có một lý tưởng, đó là sẽ có một ngày ta.....")
	
end

function Uworld1000_and()
	local name = GetName()
	if( SubWorldIdx2ID( SubWorld ) == 53 ) then  --巴陵
		Talk(1,"","Khoan nói đã! Mau ra ngoài thôn tìm võ sư đi! Trước đó hãy giết vài con heo rừng, lấy 3 miếng thịt heo đưa cho ông ta. Tọa độ <color=red>209/186<color>.")
	elseif ( SubWorldIdx2ID( SubWorld ) == 174 ) then  --龙泉村
		Talk(1,"","Khoan nói đã! Mau ra ngoài thôn tìm võ sư đi! Trước đó hãy giết vài con heo rừng, lấy 3 miếng thịt heo đưa cho ông ta. Tọa độ <color=red>197/216<color>.")
 	elseif ( SubWorldIdx2ID( SubWorld ) == 121 ) then  --龙门镇
		Talk(1,"","Khoan nói đã!! Mau ra ngoài thôn tìm võ sư đi, trước khi đi đánh vài con thú, lấy 3 miếng thịt tươi đưa cho ông ta. Tọa độ <color=red>237/239<color>.")
 	elseif ( SubWorldIdx2ID( SubWorld ) == 153 ) then  --石鼓镇
		Talk(1,"","Khoan nói đã! Mau ra ngoài thôn tìm võ sư đi! Trước đó hãy giết vài con heo rừng, lấy 3 miếng thịt heo đưa cho ông ta. Tọa độ <color=red>207/203<color>.")
 	elseif ( SubWorldIdx2ID( SubWorld ) == 101 ) then  --稻香村
		Talk(1,"","Khoan nói đã! Mau ra ngoài thôn tìm võ sư đi! Trước đó hãy giết vài con heo rừng, lấy 3 miếng thịt heo đưa cho ông ta. Tọa độ <color=red>208/184<color>.")
 	elseif ( SubWorldIdx2ID( SubWorld ) == 99 ) then   --永乐镇
		Talk(1,"","Khoan nói đã! Mau ra ngoài thôn tìm võ sư đi! Trước đó hãy giết vài con heo rừng, lấy 3 miếng thịt heo đưa cho ông ta. Tọa độ <color=red>207/214<color>.")
 	elseif ( SubWorldIdx2ID( SubWorld ) == 100 ) then  --朱仙镇
		Talk(1,"","Khoan nói đã! Mau ra ngoài thôn tìm võ sư đi! Trước đó hãy giết vài con heo rừng, lấy 3 miếng thịt heo đưa cho ông ta. Tọa độ <color=red>217/192<color>.")
 	elseif ( SubWorldIdx2ID( SubWorld ) == 20 ) then   --江津村
		Talk(1,"","Khoan nói đã! Mau ra ngoài thôn tìm võ sư đi! Trước đó hãy giết vài con heo rừng, lấy 3 miếng thịt heo đưa cho ông ta. Tọa độ <color=red>454/391<color>.")
 	end
 	Talk(5,"Uworld1000_find","Ông ấy rất thích uống rượu, đem chút mồi qua, không chừng sẽ dạy ngươi chút võ công. Đi không nhanh có thể bấm nút R để chạy.","Có thấy bản đồ nhỏ phía trên bên phải không?  Nếu không thấy nhấn tab mở ra. Phía trên có vị trí,  số thứ nhất là hướng Đông Tây, bên trái là phía Tây, bên phải là phía Đông. Số thứ hai là hướng Nam Bắc, bên trên là phía Bắc, ở dưới là phía Nam.","Cứ theo vị trí mà đi, phía dưới bên phải bản đồ nhỏ có vài biểu tượng nhỏ, ngươi xem qua sẽ biết. Giữ chuột phải chỉ vào bản đồ có thể xem các khu vực khàc. Thôi ta mệt rồi, ngươi đi đi.",name.."<#>:  Hiểu rồi.","Đúng rồi, sau này nếu không nhớ chuyện ta nói với ngươi, nhấn <color=red>F12<color>, xem thư của ta gửi cho ngươi sẽ rõ.")
end


function Uworld1000_find()
	nt_setTask(1000,10) --让玩家去找武师，任务变量设为10，环节一start
	Msg2Player("Long Ngũ bảo bạn ra ngoài thôn tìm Võ sư, trước khi đi hãy đánh thú lấy được 3 miếng thịt tươi.") 
	seteducationnpcpos()
end


function Uworld1000_good2()
	local name = GetName()
	Talk(4,"Uworld1000_high3","Ngoại công tăng sinh lực, nội công tăng nội lực. Ngũ hành tương khắc, tăng sinh lực và nội lực cũng không giống nhau. Giờ ngươi có thể thử xem, quy tắc là: tăng 1 điểm ngoại công ứng với Kim Mộc Thủy Hỏa Thổ mỗi thứ tăng 8, 5, 6, 7, 3 điểm sinh lực.",name.."<#>:  Vậy nội công thì sao?","Mỗi lần tăng 1 điểm nội công ứng với Kim Mộc Thủy Hỏa Thổ mỗi thứ tăng 1, 3, 3, 2, 4 điểm nội lực.",name.."<#>:  Thì ra là vậy, xem ra ta phải thận trong tăng điểm.","Hôm nay cũng mệt rồi, nghỉ ngơi trước đã, ngày mai quay lại tìm ta. Hãy nhớ, trước hết hãy luyện đến cấp 3")
	
end

function Uworld1000_high3()
Uworld1000 = nt_getTask(1000)
	if ( Uworld1000 == 50 ) then
		AddOwnExp(350)						
		nt_setTask(1000,60) --环节3end
		Msg2Player("Long Ngũ Ngươi đạt đến cấp 3 hãy đến tìm ta")
	end
end

function Uworld1000_high4()			
Uworld1000 = nt_getTask(1000)
	if ( Uworld1000 == 70 ) then
		AddOwnExp(350)			
		nt_setTask(1000,80) --环节4end
		Msg2Player("Long Ngũ bảo bạn đến đối thoại với Ông Chủ hiệu thuốc.")
		seteducationnpcpos()
	end
end

function Uworld1000_high8()
	nt_setTask(1000,160) --环节8end
	Msg2Player("Long Ngũ bảo bạn đạt đến cấp 5 hãy đến, bây giờ đến gặp Võ sư học khinh công.")
end

function Uworld1000_good3()
	local name = GetName()
	Talk(6,"Uworld1000_high9","Trong trò chơi bạn gặp bất cứ vấn đề gì đều có thể thông qua cách đối thoại với người chơi khác tìm trợ giúp. Nhấn<color=red> ctrl<color> dùng chuột chỉ vào người bạn muốn đối thoại là có thể đối thoại. Lúc mới bắt đầu, chỉ có thể chọn kênh <Người chơi phụ cận> để đối thoại với người khác.",name.."<#>:  Ông nói với ta nhiều thế để làm gì?","Hừ! Thử đi hỏi mọi người xem, một tên tôm tép của Tân Thủ thôn như ngươi thì có đáng gì? Ngươi tưởng mình là đại hiệp giang hồ rồi sao?",name.."<#>: Ông nóng nảy quá!","Hãy đi tìm Võ sư, đừng quên đem <color=red>5 miếng thịt tươi.<color>! Cố gắng luyện tập.",name.."<#>:......")
end

function Uworld1000_high9()
Uworld1000 = nt_getTask(1000)
	if ( Uworld1000 == 170 ) then
		AddOwnExp(800)
		nt_setTask(1000,180) --环节9end
		Msg2Player("Long Ngũ muốn bạn đi tìm người nói chuyện, sau đó đi tìm Võ sư. Đừng quên đem theo 5 miếng thịt tươi.")
		seteducationnpcpos()
	end
end

function Uworld1000_high10()
Uworld1000 = nt_getTask(1000)
	if ( Uworld1000 == 210 ) then
		AddOwnExp(400)
		nt_setTask(1000,220) --环节11end
		Msg2Player("Long Ngũ muốn bạn đến cấp 10 mới đến ông ta.")
	end
end

function Uworld1000_high11()
Uworld1000 = nt_getTask(1000)
	if ( Uworld1000 == 230 ) then
		AddOwnExp(3000)
		nt_setTask(1000,240) --环节12end
		Msg2Player("Long Ngũ bảo bạn có thể nhập môn Thập đại phái, hãy vào thôn tìm Đệ tử tiếp dẫn của Môn phái. Sau khi nhập môn đến chỗ NPC trợ giúp tìm Long Ngũ.")
	end
end

function Uworld1000_good()
	local name = GetName()
	Talk(4,"Uworld1000_high12","Có thể ấn [F5] để xem tất cả các kỹ năng đã học. Nếu muốn chuyển đổi nhanh chiêu thức, có thể nhấp chuột vào biểu tượng kỹ năng sử dụng ở dưới góc phải giao diện cho xuất hiện các chiêu thức theo hàng ngang, sau đó chỉ chuột vào chiêu thức bất kỳ.","Dùng các phím <color=red><q>, <w>, <e>, <a>, <s>, <d>, <z>, <x>, <c><color> để chuyển đổi nhanh khi sử dụng.",name.."<#>:  ồ, như thế là có thể thao tác được rồi.","Sau này luyện võ sẽ ngày càng cực khổ, ngươi chuẩn bị xong rồi thì đi đi. Đến cấp 20 đến tìm ta, ta sẽ đợi ngươi ở đây.")
end

function Uworld1000_high12()
Uworld1000 = nt_getTask(1000)
	if ( Uworld1000 == 270 ) then
		AddOwnExp(3000)
		nt_setTask(1000,280) --环节14end
		Msg2Player("Long Ngũ nói với bạn chờ đến cấp 20 đến gặp ông ta.")
	end
end

function Uworld1000_high13()
	local name = GetName()
	local curCamp = nt_getCamp();
	if  ( curCamp == 0 ) then --缺少支线npc的坐标
		Talk(3,"Uworld1000_find2","Bạn hãy đến Phụng Tượng tìm Ngạo Vân Tông, ông ta sẽ tiếp tục giúp đỡ bạn",name.."<#>:  Ngũ Gia, sau này ông có dự tính gì?","Yên tâm đi, họ Long ta không dễ chết như vậy đâu, ta còn phải đấu với bọn Kim Cẩu tới cùng!")
	elseif  ( curCamp == 1 ) then --缺少支线npc的坐标
		Talk(3,"Uworld1000_find2","Ngươi đến tìm Liễu Nam Vân, ông ta sẽ tiếp tục giúp ngươi! Ông ta ở Lâm An.",name.."<#>:  Ngũ Gia, sau này ông có dự tính gì?","Yên tâm đi, họ Long ta không dễ chết như vậy đâu, ta còn phải đấu với bọn Kim Cẩu tới cùng!")
	elseif  ( curCamp == 2 ) then --缺少支线npc的坐标
	  	Talk(3,"Uworld1000_find2","Ngươi hãy đến Biện Kinh tìm Tiêu sư của Thác Bạt Hoài Xuyên, ông ta sẽ giúp ngươi, y đang ở Biện Kinh.",name.."<#>:  Ngũ Gia, sau này ông có dự tính gì?","Yên tâm đi, họ Long ta không dễ chết như vậy đâu, ta còn phải đấu với bọn Kim Cẩu tới cùng!")
	end
end

function Uworld1000_find2()
Uworld1000 = nt_getTask(1000)
	if ( Uworld1000 == 290 ) then
		AddOwnExp(5000)
		nt_setTask(1000,300)
		Msg2Player("Long Ngũ bảo bạn đi tìm một người, y có thể giúp bạn.")
	end
end

function Uworld1000_zhenghigh1000()
Uworld1001 = nt_getTask(1001)
	if ( Uworld1001 == 320 ) then
		AddOwnExp(150000)
		prize()
		
		Msg2Player("Bạn đã hoàn thành nhiệm vụ Mạc Sầu giao, Long Ngũ vô cùng hài lòng, nhưng bước đường giang hồ chỉ mới bắt đầu.")
	end
end

function Uworld1000_zhonghigh1000()
Uworld1002 = nt_getTask(1002)
	if ( Uworld1002 == 310 ) then
		AddOwnExp(150000)
		prize()
		
		Msg2Player("Bạn đã hoàn thành nhiệm vụ sát thủ Phó Nam Băng giao, trên giang hồ bạn đã có chút danh tiếng, đây cũng không phải là chuyện tốt, trong thành có nhiều tai mắt theo dõi")
	end
end

function Uworld1000_xiepai1000()
Uworld1003 = nt_getTask(1003)
	if ( Uworld1003 == 430 ) then
		prize()
		
		Msg2Player("Bạn đã hoàn thành nhiệm vụ chủ tuyến Tà phái, sau này có lẽ có nhiều trận chiến đang chờ ngươi, một kẻ máu lạnh.")
	end
end

function education_changewuxing()
	Uworld1067 = nt_getTask(1067)
	local Uworld445 = HaveMagic(445)
	local Uworld446 = HaveMagic(446)
	local Uworld447 = HaveMagic(447)
	local Uworld448 = HaveMagic(448)
	local Uworld449 = HaveMagic(449)
	if ( Uworld445 ~= -1 ) or ( Uworld446 ~= -1 ) or ( Uworld447 ~= -1 ) or ( Uworld448 ~= -1 ) or ( Uworld449 ~= -1 ) then
		if ( Uworld445 ~= -1 ) then
			DelMagic(445)
			AddMagic(534,1)
			AddMagicPoint(Uworld445)
		elseif ( Uworld446 ~= -1 ) then
			DelMagic(446)
			AddMagic(535,1)
			AddMagicPoint(Uworld446)
		elseif ( Uworld447 ~= -1 ) then
			DelMagic(447)
			AddMagic(536,1)
			AddMagicPoint(Uworld447)
		elseif ( Uworld448 ~= -1 ) then
			DelMagic(448)
			AddMagic(537,1)
			AddMagicPoint(Uworld448)
		elseif ( Uworld449 ~= -1 ) then
			DelMagic(449)
			AddMagic(538,1)
			AddMagicPoint(Uworld449)
		end
		nt_setTask(1067,10)
		Msg2Player("Ngũ hành trước đây của bạn chỉ để hộ thân, không thể chiến đấu! Hiện đã thay đổi  kỹ năng chiến đấu cho bạn!")
	end
end